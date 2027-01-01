# Async request ownership and stale-result witnesses (#195)

This page records, for each background request flow of a repository tab, which code owns
the request and which value proves that a reply is still current (its *witness*). It also
records what makes a request stale, what happens to a late reply, who clears busy and error
state, and whether superseding a request stops its work or only discards the result. It
describes the code as it is. It is not a design proposal.

Function paths are given without line numbers. `RepoTab` is
`repo::tab_owner::model::RepoTab`. Replies reach it through `RepoTab::handle`
(`src/repo/core_seams/message_dispatch.rs`) or through a feature's private reader, which is
polled in `RepoTab::poll_as`.

## Shared mechanisms

| Mechanism | Where | Witness | Effect on late replies | Stops work? |
| --- | --- | --- | --- | --- |
| Tab channel | `messages::JobSender` (`sender`, `cancel`, `forge_generation`, `repo`); `RepoTab::{tx, rx}` | Channel identity | A reply sent to a receiver that has been dropped is lost. | No |
| Tab job scope | `tasks::Scope` (`RepoTab::_jobs`), whose `Drop` cancels its `tasks::Cancellation`; jobs inherit `JobSender::cancel` | `Cancellation` (an `AtomicBool` plus its parent chain) | Queued jobs are cancelled, and their failure continuation is sent. | Yes: queued jobs are not started, and running managed processes are stopped (see [process orchestration](process-orchestration.md#lifetime)) |
| Tab close | Dropping `RepoTab` drops `_jobs` and `rx` | Scope and channel | Every reply is lost. | Yes, as for the job scope |
| Tab suspend | `lifecycle::RepoTab::suspend` installs a new channel and `Scope`, calls `invalidate_repository_context` and `FileView::retire_reads`, and resets the private readers and graph caches | New channel and scope | Every reply already in flight is lost, including its failure continuation. The single-flight flags waiting for such a reply are released: `CiStatuses::answer_lost`, `IssueWork::answers_lost`, `StructuralSlot::answers_lost` and `PrFocus::stop_resolving`. | Yes, as for the job scope |
| Suspend guard | `lifecycle::RepoTab::{idle, background_tick}`; `JobSender::{answered, all_answered}`, counted by `spawn_with` | `Lifecycle::taken`, the answers taken in, against the jobs started | A tab suspends only when it has no `loading`, `busy_op`, snapshot, `loading_more`, `counting_worktrees`, queued actions, PR view, CI view, local CI, commit tests, rehearsal, interaction search, open diff or merge tool, task context being read or saved or unfinished work, and once every job it started on its channel has answered and `poll_as` has taken the answers in. A job that does not answer holds the tab for another `IDLE_AFTER` at most; its reply is then lost, as in the row above. | — |
| Forge generation | `forge_selection::RepoTab::forge_sender` sets `JobSender::forge_generation = Some(RepoTab::forge_generation)`. `send` wraps the reply as `Msg::ForgeResult(generation, operation, msg)` | `RepoTab::forge_generation: u64`, advanced by `bind_forge_selection` | `handle` drops the reply unless `generation == forge_generation`. A `PrPosted` for the same repository with `generation >= forge_repository_generation` is still delivered. A stale *operation* clears `busy_op` and reloads instead (see [Operations](#operations-and-busy-state)). | No |
| Context retirement | `lifecycle::RepoTab::invalidate_repository_context` / `invalidate_forge_context`, which call `invalidate_repository_insights` (or `invalidate_forge_insights`), `Search::retire`, `invalidate_repository_tool_requests` and `cochanges::State::invalidate_context`, and recurse into `parked`. The repository variant is called by `shown_now`, `suspend`, `refresh_on_focus` (window focus and F5), `invalidate_https_challenge` (connection change, or remotes changed on reload), a profile change in `app::profiles`, and worktree park and show. The forge variant is called by `bind_forge_selection`. | Per feature (below) | The feature's witness no longer matches. `invalidate_repository_tool_requests` also closes an open Repository tools dialog. | Commit search cancels its child token; after `refresh_on_focus` a search that was in flight is asked again once the reload is in (`search_after_load`). For the others, see their rows. |
| `Msg::Then` closures | `job_submission::RepoTab::{then, then_or, then_or_on, here_or_later}`; `forge_then` and `forge_then_or` | None of its own | The closure runs against whatever state the tab has when the reply arrives. Each caller must check its own witness. | No |
| Submission failure | `job_submission::spawn_with`: queue rejection, cancellation while queued, or a panic sends `failed(error)` | — | Every submission says what a lost job answers. `then`, `here_or_later` and `forge_then` take only results that can say so (`job_submission::LostAnswer`, implemented for `Result<T, String>`), and their continuation runs with that error, after the status line says why the job was lost. The callers of `spawn_or`, `then_or`, `then_or_on` and `forge_then_or` pass the failure themselves. Reads that nothing waits for (identity, submodules, the conflicted file's check) pass `Msg::JobPanicked`, which only sets `RepoTab::status`. | — |

A request follows the same path in every flow below. Each flow table names the witness that
the final check compares.

```mermaid
stateDiagram-v2
    [*] --> Issued: feature records witness (counter, id, Arc, flag)
    Issued --> Queued: spawn_or / then / then_or / reader.queue
    Queued --> Cancelled: tab scope or child token cancelled
    Queued --> Running: worker picks job
    Running --> Replied: job sends Msg on tx
    Cancelled --> Replied: failure continuation
    Replied --> Lost: receiver replaced (suspend) or dropped (close)
    Replied --> Checked: RepoTab::handle / reader poll
    Checked --> Applied: witness matches current state
    Checked --> Discarded: witness superseded
    Applied --> [*]
    Discarded --> [*]
    Lost --> [*]
```

## Repository reads

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| Full reload | `core_seams::load_requests::RepoTab::reload`, which sends `Msg::Loaded` through `spawn_or` | None on the reply. At most one reload runs per tab (`RepoTab::loading`); a reload asked for meanwhile sets `reload_again`. `Loaded::read` (from `RepoTab::reads`) orders only the working tree and the submodules. | Suspend and close (lost reply). A reload while sleeping calls `start_deferred` instead. | `load::RepoTab::loaded` always applies refs, history, stashes, remotes and the other fields. It applies `work` only when `newer(read, &mut work_read)`, and submodules only when `newer(read, &mut submodules_read)`. | `loaded` clears `loading` and sets or clears `load_error`. A panic or rejection comes back as `Msg::Loaded(Err)`. | Never superseded (single flight). Only tab close cancels it, because `idle()` blocks suspend while `loading`. Leaf reads use `tasks::read` and inherit the tab token. |
| Working-tree status | `load_requests::RepoTab::reload_status`, which sends `Msg::Status(read, …)` through `spawn_or` | `RepoTab::work_read: u64` (last applied) and `work_pending: u64` (last asked), from `RepoTab::reads` | Any newer read: a reload, another status read, or a submodule read (all share `reads`) | `handle` drops `Status(read, _)` when `read <= work_read`. `load::RepoTab::status_arrived` applies `Ok` and sets `work_read`. An `Err` only sets `status`. A rejected or panicking read answers with `Err`. | `status_arrived` (for `Ok` and `Err`) and `take_loaded` clear `work_pending` when `read >= work_pending`. | Discard only |
| Submodules | `load_requests::RepoTab::reload_submodules`, which sends `Msg::Submodules(read, list)` | `RepoTab::submodules_read: u64` | A newer read | `handle` applies the list only when `newer(read, &mut submodules_read)`. | No busy flag | Discard only |
| Refs check | `load_requests::RepoTab::recheck`, which sends `Msg::RefsCheck` | None | — | `handle` reloads when the refs differ from `RepoTab::refs`. Lateness only causes an extra reload. | — | — |
| Identity | `load_requests::RepoTab::reload_identity`, which sends `Msg::Identity(request, …)`; `take_loaded` also sets `identity` | `RepoTab::identity_read: u64` (last applied), against `RepoTab::identity_requests: u64`, which `reload_identity` advances. A reload carries the number reached when it started (`Loaded::identity`). | A newer `reload_identity`, or a reload started after it | `load_requests::RepoTab::identity_arrived` applies `Identity(request, _)` only when `request > identity_read`. `take_loaded` applies the reload's identity only when its number is `>= identity_read`: the reload started after those reads, and before any later one. | No busy flag | Discard only |
| Worktree counts | `load_requests::RepoTab::count_worktrees`, which sends `Msg::WorktreeCounts` | Single flight: `RepoTab::counting_worktrees`, with `recount_worktrees` for a follow-up | — | `worktrees_counted` applies counts by path. | `worktrees_counted` clears `counting_worktrees`. The failure continuation sends empty counts. | Discard only |
| History pages | `load_requests::RepoTab::load_more`, which sends `Msg::More(generation, excluded, page)` | `RepoTab::history_gen: u64`, advanced by `take_loaded`. `log_stream` is keyed by the same generation. | A reload (`take_loaded`). Suspend clears `log_stream`. | `handle` drops a reply whose `generation != history_gen`. A reply whose excluded namespaces no longer match only clears `loading_more` and `log_stream`. `load::RepoTab::more_loaded` skips hashes it already has. | `more_loaded` (current generation) and `take_loaded` clear `loading_more`. | Discard only. The `git log` stream is dropped. |
| Navigation to a commit not loaded yet | `navigate::target::RepoTab::goto_target` keeps `RepoTab::pending_goto: Option<PendingGoto>` while it pages | The `PendingGoto` value | `retire_navigation_restore`, on a direct selection and on other destination actions; `suspend` | A page that arrives after the user picked something else finds `pending_goto == None` and does not select anything. | — | — |

## Views

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| Commit detail | `navigate::RepoTab::fetch_detail` sends `Msg::Detail` or `Msg::DetailPrefetched` through `spawn_selection` | `RepoTab::detail_hash: Option<String>` plus `RepoTab::detail_cancel` (a child of the tab token) | A new selection, which cancels `detail_cancel` | A cancelled job replies as `DetailPrefetched`, which only fills the caches. `detail_cache::RepoTab::detail_arrived` always caches, and shows the detail or error only when `detail_hash` matches. Commit content is immutable, so an A→B→A match still shows the correct commit. | `detail_arrived` (`detail_error`) | Yes: the queued job is cancelled and the process observes `detail_cancel`. |
| Detail extras | `detail::extras::RepoTab::load_extras` | `Extras::hash` | A new commit | Dropped for another commit (tested) | — | Discard only |
| All files of a commit | `detail::all_files::AllFiles::wait_for`, which sends `Msg::TreeFiles(hash, …)` | `AllFiles::of: Option<String>` | Another commit | `AllFiles::arrived` drops other hashes. | — | Discard only |
| Files prefetch | `navigate::RepoTab::prefetch_files`, which sends `Msg::FilesPrefetched` | Single flight: `FilesCache::reading` | Suspend resets `reading`. | Only fills the cache | `files_prefetched` clears `reading`. | Discard only |
| Diff text | `diff_navigation::RepoTab::refresh_diff`, which sends `Msg::Diff(request, …)` through `spawn_or` | `DiffView::request: u64`, from the process-wide `diff::open::DIFF_REQUESTS` counter. A reopened view never reuses an id. | `DiffView::next_request` (a refresh or reopen), closing the view, suspend (`diff = None`) | `DiffView::arrived` drops `request != self.request`. | No busy flag. `data` stays `None` until the current reply arrives; a rejected or panicking read answers with `Err`. | Discard only |
| Diff file, rich and rendered views | `load_diff_file`, `load_diff_rich`, `load_diff_rendered` | `DiffView::request`, plus `rich_load` and `rendered_load` | A new diff request, a new rich or rendered load | `DiffView::file_arrived`, `rich_arrived` and `rendered_arrived` compare both ids. | — | Discard only |
| Structural diff | `diff::structural::RepoTab::load_diff_structural`, which sends `Msg::DiffStructural(ids, …)` | `RepoTab::structural_slot` (`StructuralSlot { running: Option<(u64, u64)>, waiting }`), with `waiting` for one follow-up | A newer diff request, or a pending follow-up | `structural_arrived` drops ids that are not running. `Structural::arrived` applies only when `ids.0 == view.request`. | `structural_arrived` frees the slot (`StructuralSlot::ended`), and so does suspend. | Discard on supersede. Tab close cancels the preparation and the tool (tested). |
| Conflict editor (remote) | `diff_navigation::RepoTab::open_diff_of_lines`, which sends `Msg::ConflictOpened(generation, …)` | `RepoTab::conflict_generation: u64`, plus the open diff's path | Another diff opening | `conflict_opened` and `conflict_changed` require the generation, the path and an open conflicted diff. | `ConflictSaved(generation, …)` clears `saving` of the editor that asked, also when the save is lost. | Discard only |
| Conflict solvers | `conflict_edits::RepoTab::solve_with_mergiraf`, which sends `Msg::Mergiraf(generation, …)`, and `unity::merge::RepoTab::smart_merge_conflict` through `then` | `ConflictEditor::generation` | Closing the editor, or opening another one, also for the same file | `mergiraf_done` and `smart_merge_done` look the editor up with `RepoTab::conflict_editor(generation)` and drop an answer whose editor is gone. | Both clear `ConflictEditor::solving`, also when the solver is lost. | Discard only |
| File history, blame and text | `core_seams::file_navigation` loads through `then_or`; the replies are re-dispatched as `Msg::FileHistory`, `Msg::Blame` and `Msg::FileText` | `FileView::generation` and `blame_generation` (from `file_view::next_generation`), the `FileView::pending` slot tokens, and the probe's `ProbeState::active` and `input_check` | `invalidate_mutable_file_view` (a reload, or a status change seen by the probe), `retire_reads` (suspend), opening another file | `file_view::loading::RepoTab::finish_file_load` requires the slot token and the generation. `handle` then re-checks the generation, path and revision. `finish_file_probe` requires `probe.active == check`. | `finish_file_load` frees the slot and schedules a retry on `tasks::BUSY`. | Discard only |
| Comparison | `navigate::RepoTab::reload_compare` and `pr_view::select`, which send `Msg::Compare(request, …)` | `Compare::request`, from `RepoTab::compare_requests: u64`, and the request `RepoTab::pr_focus` waits for (`PrFocus::resolves`) | A new comparison. A file-system reload does not replace a pending PR selection. | `handle` applies the reply only when `c.request == request`. | `pr_selection_arrived` ends that wait (`PrFocus::resolved`) only for the matching request; a rejected or panicking PR selection answers with `Err` (`forge_then_or`). Suspend clears it, and the reload after resuming reads the comparison again. | Discard only |
| Interactive rebase editor | `rewrite::RepoTab::interactive_rebase`, which sends `Msg::RebaseCommits { request, … }` | `RepoTab::rebase_commits_request: u64`, which `interactive_rebase` advances | A newer `interactive_rebase` | `rewrite::RepoTab::open_rebase` drops a reply (`Ok` or `Err`) whose `request` is not the last asked for. For the current one, a non-empty `Ok` makes it close `diff`, `conflict` and `file_view` and replace `rebase`; an empty list or an `Err` sets `status`. Running the rebase is guarded separately by `rebase_ready` (the editor id, the branch guard, and `HEAD` unchanged). | No busy flag | Discard only |
| Task context | `worktree_tab::task_context` (`read_task_context`, `write_task_context`), through `then_or` | `Window::pending: Option<u64>`, from `task_context::State::requests`. One read or write runs per window. A write also compares what is saved with `Window::base`, holding the contexts' lock. | Opening the window on another branch, or closing it. A window left during a save is kept in `State::left`, so its answer is still taken. | `asking_task_context` finds the window with that `pending`, shown or left; without one the reply is dropped. | The reply clears `pending`; a rejected or panicking job answers with `Err`. `State::busy` keeps the tab from suspending meanwhile. | Discard only. A write under way is completed. |
| Next steps in the worktree switcher | `worktree_tab::task_context::RepoTab::refresh_task_index`, through `then` | `State::index_read` (when, and the repository key), at most one read a minute | Another repository key; a write or a followed rename asks again | Applied only for the same repository key | No busy flag | Discard only |

## Forge views

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| PR list | `load_requests::RepoTab::load_prs`, which sends `Msg::Prs(asked, …)` through `forge_sender` | `PrList::last_asked` of `RepoTab::prs`, plus `forge_generation` | A newer `load_prs`, `retire_pr_list` (refresh), `bind_forge_selection`, `notice_connections` | `handle` drops both `Ok` and `Err` when `prs.last_asked() != Some(asked)`, so a stale `Err` cannot set `PrList::error`. | `prs_arrived` (current request only) | Discard only |
| PR detail and files | `pr_view::RepoTab::load_pr`, which sends `Msg::PrDetails(request, …)`; the files follow with the same id | `PrView::request`, from `PrFocus::next_read` of `RepoTab::pr_focus`, plus `forge_generation` | A newer `load_pr`, `notice_connections` (`PrView::account_changed`), `close_pr`, `bind_forge_selection` | `pr_details_arrived` and `pr_files_arrived` require `v.request == request`. | Those two functions clear `PrView::loading` (current request only). A failed or refused read answers with `Err` (`spawn_or`). `PrDraft::settling` holds the request that settles it (see PR posting). | Discard only |
| PR posting | `pr_review::send`, which sends `Msg::PrPosted { hosting, … }` | No request id. `PrDraft::posting` is single flight per PR number. `hosting` is compared with `load::same_repository`. | A move to another repository | Replies for another repository are dropped in `handle`. `pr_posted` always settles the draft. | `pr_posted`, which a post lost before it was sent also reaches, with `Err` (`spawn_or`); then `settling` (the id of the read `pr_posted` started, moved to a newer `load_pr` of the same page) is released by that read's answer whichever PR is shown: details that are an error or for a page no longer shown, or the files. `bind_forge_selection` releases it too. | No (it is a mutation) |
| CI status dots | `ci_status::RepoTab::load_ci`, which sends `Msg::CiStatuses(fresh, …)` through `forge_sender` | Single flight: `CiStatuses::loading`, with `superseded: bool` for a changed project set or account. `fresh` is not an identity. | `CiStatuses::account_changed` and `moved_to` keep `loading` and set `superseded`. `bind_forge_selection` resets `ci`. | `CiStatuses::arrived` drops a superseded reply and schedules a new read. | `CiStatuses::arrived` clears `loading`. Suspend clears it through `CiStatuses::answer_lost`. | Discard only |
| CI explorer runs, jobs and log | `ci_view` (`load_ci_view`, `load_ci_jobs`, the log toggle) | `CiView::request` and `log_request`, from the process-wide counter `ci_view::REQUESTS`; jobs also match the run | `CiAct::SelectRun`, reopening, `bind_forge_selection` | `ci_runs_arrived`, `ci_jobs_arrived` and `ci_log_arrived` filter on their ids. | `ci_runs_arrived` and `ci_jobs_arrived` clear `loading`. A rejected or panicking read answers with `Err` (`spawn_or`). | Discard only |
| CI re-run and cancel | `ci_view::RepoTab::ci_act`, which sends `Msg::CiActed(request, label, …)` | `CiView::acting: Option<u64>`, from `ci_view::REQUESTS`; single flight per view | Reopening or replacing the view | `ci_acted` reports the outcome, but releases `acting` only when it matches `request`. | `ci_acted` | No (it is a mutation) |
| Issue picker | `issue_work`, via `issue_then` (`forge_sender` for forge issues, the plain `tx` for trackers) | `IssueWork::requests: u64`, the connection context, and whether the picker is open | A newer request, `forge_issues_changed`, a connection change | The continuation drops non-matching replies. | `issue_then` goes through `then_or_on`, so a list lost before it ran answers with `Err`, which the picker shows with Retry. Suspend does the same for a picker still waiting (`IssueWork::answers_lost`). | Discard only |
| Issue refresh | `issue_work::refresh` `refresh_issue` | Single flight: `IssueWork::refreshing: Option<(String, u64)>`, the branch and the request from `IssueWork::refreshes` | `forge_issues_changed` (called by `bind_forge_selection`) and suspend (`answers_lost`) clear it | The continuation goes on only for the request still in `refreshing` (`refresh_ended`); an older one does nothing. | The continuation, also with the `Err` of a read lost before it ran | Discard only |
| HTTPS sign-in retry | `https_recovery` | `https_recovery::Ticket` (`generation` from `RepoTab::https_generation`, the path, the connection context and the remotes), checked by `https_ticket_current` | `invalidate_https_challenge`, called from `notice_connections`, from `take_loaded` when the remotes change, and from `forget_https_memory` | The `sign_in` and `switch_https` continuations refuse a ticket that is not current. `last_op` is re-run only for a current ticket. | `invalidate_https_challenge` clears `https_challenge` and `https_checking`. | Discard only |

## Feature readers

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| Commit search | `commit_search::RepoTab::run_search`, which sends `Msg::Search(request, …)` | The pointer identity of `Search::pending: Option<Arc<Request>>` (`Arc::ptr_eq`), then `Request::current`, which re-checks the path, the query and mode, the roots, the order, the excluded namespaces and the connection generation (`u64::MAX` is refused) | A new `run_search`, `toggle_search`, context retirement (after a focus refresh or F5, a search in flight is asked again once the reload is in), `Drop`, suspend | `search_done` ignores a reply that is not pending. A pending reply that is no longer current only retires it. | `Search::retire` clears `running`. Only a current reply sets `problem` or calls `goto`. | Yes: `Request::cancel` is the job's cancellation token. |
| Cochange | `cochanges::State` (`poll_cochanges`, then `State::context`, then `State::read`) | `cochange_owner::requests::Requests { generation, pending: Option<Request> }`, with `checked_add` (exhausted means no new read), plus the reader's own generation | A head or repository change, `invalidate_context`, hiding or sleeping (`State::suspend`), `Drop` | `State::complete` calls `Requests::finish`. Stale success and error are both dropped. | `reader.busy()`; `State::error` is set only by an accepted reply. | Yes: `Reader::cancel` cancels the child scope. |
| Repository tools | `Dialog::RepositoryTools(Owner)` and `RepoTab::deferred: DeferredCache`; replies come as `Msg::Then` | `repository_tools::lifecycle::Ticket<S> { origin, scope }`. `Ticket::settle` requires `origin == Owner::id` (from the process-wide counter `REQUESTS`) and `scope ==` the current `owner::Scope` (path, profile, `DeferredCache` epoch, connection, choices, sign-in generation). `poll_deferred` and `poll_outbox` require `pending` or `outbox_poll == Some(request)`. | `invalidate_repository_tool_requests` (`Cache::reset_requests` advances the epoch with `checked_add(..).expect(..)`, so an exhausted epoch panics, and clears `pending`, `automatic`, `outbox_poll`, `reading` and markers; the caller also resets `outbox_reading` and `outbox_last` and closes the dialog), a scope change, closing or restarting the dialog | `Ticket::settle` returns `Completion::Ignore` for a stale ticket, and `Owner::complete` then applies nothing. Mutation completions always reach `op_done` first. | `reset_requests` clears `reading`; `invalidate_repository_tool_requests` clears `outbox_reading` and `outbox_last`. Only a current failure writes the result or a notice. | Discard only, until suspend or close drops the tab scope |
| Branch bands and graph topology | `history_reader::Reader<T>` (`RepoTab::band_reader`, `topology_reader`) | `Reader`'s private `generation: u64` (`wrapping_add`) | A new `queue` (every graph rebuild re-queues), `cancel`, suspend (the reader is replaced), `Drop` | `Reader::poll` returns only the current generation's result. | `Reader` | Yes: a child token and an `active()` check |
| Line dossier, symbol biography, symbol navigation, saved views, content recovery, working drafts | `saved_views::reader::Reader<T>` in each feature | The reader's `generation` (saved-view pages also match `history_gen`) | Hiding, closing the feature or dialog, `cancel` | Dropped by generation. These readers are not retired by `invalidate_repository_context`. A late working-drafts history or preview opens only over the dialog that waits for it (`Dialog::WorkingDraftLoading`); a history that comes later still sets whether drafts are kept. | The reader | Yes: the reader cancels its scope. |
| Insights | `insights::context::Read { namespace, lifetime: Weak<()> }` | `Read::current`, which checks the `Weak` pointer and the namespace generation | `invalidate_repository_insights`, which replaces `read_lifetime`; `invalidate_forge_insights` | Dropped | Per sub-reader | Discard only, except the cherry-pick planner's rehearsal: dropping `cherry_plan::Running` stops its picks and its test command, and its scratch worktree is removed. A patch ledger change under way is still written, whole. |

## Tab, worktree, watcher and remote lifecycle

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| Suspend and resume | `lifecycle::RepoTab::{background_tick, suspend, shown_now, reopen_after_resume}` | New channel and `Scope`; `RepoTab::resume_select` and `resume_diff` hold the place | `Lifecycle::background` after `IDLE_AFTER` (30 min) with `idle()` true and every answer taken in, or a further `IDLE_AFTER` without them | Lost. `loaded` clears `resuming` and, after a reload that succeeded, calls `reopen_after_resume`. After a failed one, `resume_select` and `resume_diff` wait for the next reload that succeeds, and a suspend meanwhile keeps them. The selection is restored only if its hash is in `index`. | `loaded` clears `resuming`. | Yes, the old scope is cancelled. |
| Timeline save | `timeline::persistence::RepoTab::save_timeline` through `then_or_on` with a token of its own | The generation `timeline::store::ask` gives each write asked for | A newer save of the same file | An older write that runs late is skipped. `store::load` answers with a write still asked for, so a tab opened again never reads the older file. | `timeline_error` holds a failed write. | No: the write outlives a closed or suspended tab, and `App::on_exit` and `app::after_exit` write what is left when gitcraft quits. |
| Tab close | Dropping `RepoTab` (it has no `Drop` impl of its own) | Scope and channel | `app::tabs::close_tab` | Lost. Late sends fail silently. Parked views drop with the tab. `Terminal::drop` kills its PTY child. | — | Yes, including running mutations, whose `OpControl` is a child of `tx.cancel` (built by `running::RepoTab::follow_op`) |
| Worktree park and show | `RepoTab::parked: Vec<Box<RepoTab>>`, polled by `worktree_tab::RepoTab::poll_parked`, which calls `poll_parked_view` (`shown = false`) | Each parked view keeps its own `tx`, `rx` and `_jobs` | Parking calls `invalidate_repository_context` and drops the remote `poller`. Showing calls it again, then rewatches a remote view and reloads. | Replies reach the parked view's own `rx`, so they apply only to that view. File-change reloads, fetch and CI are skipped while parked. | Each view clears its own state. | Reads and mutations keep running. A view evicted by `parked_to_drop` is dropped, which cancels its work. |
| Folder watcher | `watch::RepoTab::watch`, which sends `Msg::Watcher(watch, …)` through a sender that ends with this setup (`JobSender::ending_with`) | `RepoTab::watches`: the number of the latest setup, and `watch_cancel`, what cancels it (a child of the tab token). `RepoTab::next_watch` renews both | A new `watch`, suspend | `handle` accepts a watcher only when `watch == watches` and the tab is not sleeping. Otherwise it is dropped, which stops the OS watch. | — | Yes, between steps: a superseded setup that is still queued never starts, and `start_watcher` checks before and after it watches the tree. The recursive walk itself is `notify`'s and cannot be interrupted, so one under way runs to its end and is then discarded. |
| Remote polling (SSH/WSL) | `watch_remote::Poller` | One look at a time (`Poller::running: Arc<AtomicBool>`, reset by a guard even when a queued look is purged), its own `Scope` (a child of the tab token), and the `watches` stamp | Replacing the poller, park, suspend | A cancelled look sends nothing. A late look sends to an `fs` sender whose receiver is gone, and its `Watcher` stamp is rejected. | The `Finished` guard clears `running`. | Yes: dropping the poller cancels its scope. |
| Remote shell reads | `remote::shell::Shell` and its pool | The job's ambient cancellation (`tasks::cancellation()`) | Tab scope, ticket drop | A cancelled read returns `TimedOut`, and `begin_cleanup` closes stdin so the remote side stops the command. `output_written_late_stays_out_of_the_next_answer` covers late output. | — | Yes (cooperative). A broken network can prevent confirming the remote cleanup. |
| Connection or credential change | `load_requests::RepoTab::notice_connections` | `RepoTab::connection_generation` and `connection_context` | `connections::generation()` or `current()` changing | Clears credentials, the PR list, CI, `ci_view` and avatars; takes a new `PrFocus::next_read`; `PrList::account_changed` sets the list's `asked` to a fresh `Instant` (so older `Prs` replies no longer match); recurses into `parked`. Jobs already running keep the context they captured. | Same function | Discard only |
| SSH setup dialog | `ssh_setup::State` | A private channel per request plus an `active` flag | `cancel_worker`, a profile change | Discarded by `poll` | The dialog | The worker runs under a parentless `Scope`, so it stops only when the dialog state is dropped. The dialog counts as unfinished work, which blocks suspend. |
| Terminals | `terminals::Terminals`, `terminal::Terminal` | — | — | No request/reply flow: `Terminal::spawn` is synchronous and PTY I/O stays on the terminal's own threads. No stale-result risk. | — | `Drop` kills the child. |

## Operations and busy state

| Flow | Owner | Witness | Invalidated by | Late or stale reply | Busy and error cleared by | Stops work? |
| --- | --- | --- | --- | --- | --- | --- |
| Git operations | `operation_plan::start::RepoTab::run_ops_ex` and the other starters; `RepoTab::{busy_op, running, waiting}` | None on `Msg::OpDone`. `busy_op` admits one operation per tab, and the reply is delivered exactly once (success, panic, rejection and cancellation share one failure slot in `spawn_with`). Every function that takes the slot first checks that it is free, or is called only by one that does; `direct_tests/operation_admission.rs` scans the sources as text and fails for a new one that never looks at the slot before taking it. | — | `operation_plan::completion::RepoTab::op_done` always applies. | `op_done` clears `busy_op`, takes `running`, and runs `after_op`, which starts the next item in `waiting`. | `cancel_op` cancels `OpControl`. A queued job is purged and still delivers `OpDone(Err)`. A running one stops its process. |
| Forge operations (create PR, stack publish, fork approval) | `forge_operation_sender` (`forge_operation = true`) | `forge_generation` | `bind_forge_selection` (which does not clear `busy_op`) | `handle` drops the continuation, calls `stale_fork_operation_finished`, clears `busy_op`, `op_started` and `running`, sets a notice and reloads. Because `busy_op` still belongs to that operation, clearing it is correct. It then starts what waited for it, or drops it after a cancel or failure (see [Gaps](#gaps), item 3). | The stale branch in `handle` | No |

## Gaps

These were found while writing this page, and have been fixed since. Each item says how.

### Stale replies and busy state

1. **Fixed in [#259](https://github.com/JKamsker/gitcraft/pull/259): CI dots stopped updating after a suspend that interrupted a CI read.**
   `ci_status::RepoTab::load_ci` sets `CiStatuses::loading`, and `suspend` did not reset
   it, so the reply was lost with the old channel. After resume, `take_loaded` and
   `refresh_ci` reached `load_ci`, which returned early because `loading` was still true,
   and `poll_ci` never fired, because `load_ci` had cleared `ci.next`. Background tabs keep
   polling CI (`app::frame` polls every tab with `shown = true`), and `background_tick`
   runs right after `poll` in the same frame, so a read started by `poll_ci` in that frame
   was in flight when the tab suspended. A tab now waits for that answer (see the suspend
   guard above), at most a further `IDLE_AFTER`; for one that never comes, `suspend` calls `CiStatuses::answer_lost`, which
   clears `loading`, `superseded` and `loaded`, so the refresh after the resume reads the
   statuses again. No identity is needed: the lost reply was sent to a receiver dropped
   with the old channel. `idle()` still does not check `loading`
   (`direct_tests/ci_status_suspend_tests.rs`).
2. **Fixed in [#259](https://github.com/JKamsker/gitcraft/pull/259): an old CI re-run or cancel released a newer one's busy state.**
   `ci_view::RepoTab::ci_acted` set `acting = false` on whichever `ci_view` was open, and
   `Msg::CiActed` carried no request id. Opening CI for commit A, pressing Cancel, then
   opening commit B and pressing Re-run before A answered let A's reply re-enable B's
   buttons. `CiView::acting` now holds the action's request number from
   `ci_view::REQUESTS`, and `Msg::CiActed` carries it. Only the matching reply releases the
   buttons and schedules the re-read; an older reply from the current forge generation still
   reports its outcome in the status line (`ci_view::act_tests`). A reply sent before the
   forge selection changed is dropped with the old channel and reports nothing
   (`forge_selection_tests`).
3. **Fixed: a stale forge operation left queued actions stranded.** The stale-operation
   branch of `RepoTab::handle` (`Msg::ForgeResult` with `operation = true`) now goes through
   `running::release::RepoTab::stale_forge_operation_ended`. It also clears `running` and calls
   `running::release::RepoTab::busy_op_released`, which runs `running::RepoTab::after_op` once
   the slot is free, so what waits in `RepoTab::waiting` starts. As after `op_done`, the
   waiters are dropped instead (and named in the status) when the operation was cancelled or
   its `OpDone` reply failed; a fork approval's reply is a continuation, so its outcome is not
   known and counts as done. When a waiter replaces the status line, the stale operation's
   notice stays as a toast (`finished`). Like `op_done`, it starts the waiter before its reload
   lands: Fetch and Pull read what they need from Git when they run, and Push uses the branch
   checked out, which a forge mutation does not move. `direct_tests/stale_operation_queue.rs` reproduces it: Create PR, Fetch queued, the
   primary forge changed in another tab of the same repository (and, separately, a remote URL
   change), and checks that Fetch starts.
   The feature completions that set `busy_op = None` themselves call `busy_op_released` too,
   among them `forks::approval_result` (`forks/busy_release_tests.rs`), `cleanup`, `bisect`,
   `email`, `devcontainer`, `release` and `resolver`. `busy_op_released` does nothing while
   another operation holds the slot, so a preparation step that went on to start its
   operation leaves the waiters to that operation's `op_done`. Its `ok` is false only for a
   failure the status line reports, where the dropped waiters are named.
   `fence_view`'s check before an operation leaves the waiters queued while its confirmation
   dialog is open (`fence_asking`), so that they do not run ahead of the operation asked
   first, whatever else ends meanwhile. Once the dialog is gone, `fence_dialog_answered`
   leaves them to the operation if it was confirmed and started. Otherwise it drops them and
   names them in the status, as after a cancelled operation (`fence_view/waiters_tests.rs`).
4. **Fixed in [#264](https://github.com/JKamsker/gitcraft/pull/264): a focus refresh dropped a running commit search and did not restart
   it.** `RepoTab::refresh_on_focus` (and F5 through `refresh`) calls
   `invalidate_repository_context`, which calls `Search::retire`. `run_search` had already
   cleared `Search::edited`, so nothing re-ran the search after the reload, and the box
   showed the new query while `searched` and `results` still belonged to the previous one.
   `refresh_on_focus` (through `refresh_search`) now marks a search that was in flight
   (`Search::rerun`, keeping `running` set), and `loaded` asks it again
   (`search_after_load`) once the reload is in and no further reload is queued, whether
   the reload succeeded or failed. Asked straight away it would capture the old `log_from`
   and order, and a reload that changes them (a hidden branch deleted elsewhere) retires it
   again in `take_visibility` or `take_order`. The old request's child token is still
   cancelled, and a closed, cleared, edited or answered search is not re-run
   (`commit_search::refresh_tests`).
   The same retirement closes an open Repository tools dialog
   (`invalidate_repository_tool_requests`). That is intended: the dialog's result and its
   confirmation describe the repository as it was read before the refresh, so neither may be
   acted on after it. No other dialog is closed
   (`a_refresh_closes_the_tools_dialog_and_no_other`).
5. **Fixed in [#264](https://github.com/JKamsker/gitcraft/pull/264): a PR draft could stay in `posting`.** After a successful post,
   `pr_review::send`'s `pr_posted` sets `posting` and `settling` and calls `load_pr`. If the
   PR view was closed, another PR was opened, or the account changed before that read
   answered, `pr_details_arrived` and `pr_files_arrived` dropped the reply (wrong `request`),
   so `settling` was never released and `forge_change_blocked` stayed true. Now `settling`
   holds the id of the read that settles it, and that read's answer settles the draft
   whichever PR is shown; a newer `load_pr` of the same page takes it over. Both reads use
   `spawn_or`, so a refused or panicking read answers too. `forge_change_blocked` counts only
   drafts whose post is still on its way (`PrDraft::sending`): a draft waiting only for its
   page to be read again is released by `bind_forge_selection` anyway
   (`pr_review::settling_tests`).
6. **Fixed in [#273](https://github.com/JKamsker/gitcraft/pull/273): an old issue refresh
   cleared a newer one's flag.** The `refresh_issue` continuation set `refreshing = None`
   before checking anything. A refresh of a tracker issue uses the plain `tx`, so it is not
   dropped by the forge generation: after a forge change (`forge_issues_changed` clears the
   flag) and a new refresh, the old continuation cleared the new flag and a second refresh
   could start. `IssueWork::refreshing` now holds the branch and the refresh's request (from
   `IssueWork::refreshes`), and the continuation (`issue_work::refresh`) goes on only for the
   request still awaited (`refresh_ended`). `issue_then` takes a failure (through
   `then_or_on`), so a refresh lost before it ran answers with its error: the flag is
   released and the status line says why. The picker's list does the same, so the picker
   shows the error and Retry instead of loading forever (`issue_work::tests::lost_answers`).
7. **Fixed, first in [#273](https://github.com/JKamsker/gitcraft/pull/273): a lost job left
   busy flags set.** `spawn`, and so `then` and `forge_then`, turned queue rejection,
   cancellation and panics into `Msg::JobPanicked`, which only sets `status`. The callers that
   set a flag which held up the tab were given `spawn_or`, `then_or`, `then_or_on` or
   `forge_then_or` first, whose failure answers like a failed job:
   - `reload_status` answers `Msg::Status(read, Err)`, and `status_arrived` clears
     `work_pending` for an `Err` as for an `Ok`. Keyboard staging (`keyboard_commands`,
     `partial_patch_edits`) and the staged test lane no longer wait for a read that failed.
   - `issue_work`'s `issue_then` (item 6).
   - Fixed in [#264](https://github.com/JKamsker/gitcraft/pull/264): `load_pr` and the files read that follows use `spawn_or`, so they no
     longer leave `PrView::loading` or `PrDraft::settling` set.
   - `pr_review::send` answers `PrPosted` with `Err`, which releases `PrDraft::posting` (and
     so `forge_change_blocked`).
   - `ci_view` answers `CiActed`, `CiRuns`, `CiJobs` and `CiLog` with `Err`, which releases
     `CiView::acting`, `CiView::loading` and the log.
   - `refresh_diff` answers `Msg::Diff(request, Err)`, so the diff shows the error and
     `data_request` catches up with `request`.
   - `pr_view::select` answers its comparison with `Err`, which ends
     the wait of `PrFocus`.
   - The starters that hold `busy_op` across a `then` use `then_or`: fold's in-progress
     check, the agent-fence check, the parallel bisect's mark, the release's check before it
     goes on, and the resolver's apply, put-aside, drop and bring-back. So does `pick_lines`
     for a repository on another machine. The failure runs the same continuation as a failed
     job, which clears `busy_op` and calls `busy_op_released`, so the tab's other operations
     no longer wait forever.

   `repo::tests::lost_jobs`, `ci_view::act_tests`, `pr_review::settling_tests` and
   `issue_work::tests::lost_answers` record the failure continuations with
   `record_rejected_jobs` and check that each flag is released.
   The flags that block only their own feature followed: `spawn` is gone, and `then`,
   `here_or_later` and `forge_then` no longer compile for a result that cannot say it was
   lost, so a lost job no longer skips its continuation (see [Shared mechanisms](#shared-mechanisms)).
   `lose_jobs` tests this for, among others, `ConflictEditor::{solving, saving}`,
   `rerere.busy`, `agents.reading`, `authorship.loading`, `dco.reading`, `detached.checking`,
   `fence.checking`, `lfs_locks.busy`, `lfs_storage.listing`, `owners.reading`, the reflog
   view's `loading`, `remerges.checking`, the surgery editors' `busy` and the `unity` checks,
   each next to its feature's tests.
8. **Fixed in [#273](https://github.com/JKamsker/gitcraft/pull/273): suspend kept other
   single-flight flags set.** `idle()` does not check `structural_slot`,
   `issue_work.refreshing` or the wait of `pr_focus`, and a request still in flight when the
   tab suspended left its flag set after resume (for the structural slot,
   `load_diff_structural` then kept deferring). As it does for the CI dots
   (`CiStatuses::answer_lost`), `suspend` now releases them: it frees `structural_slot` (the
   diff goes with the suspend), ends the wait of `pr_focus` (the reload after resuming
   reads the comparison again), and calls `IssueWork::answers_lost`, which clears
   `refreshing` and gives a picker still waiting for its list an error to retry from
   (`a_suspend_lets_go_of_the_reads_whose_answers_it_lost`).
   The other flags needed no list of their own: the tab now waits for the answers of the jobs
   it started before it suspends (the suspend guard above,
   `a_tab_waits_for_the_answers_on_their_way_before_it_is_suspended`). These releases remain
   for a job that takes longer than the tab waits.
9. **Fixed: the interactive rebase read had no witness.** `Msg::RebaseCommits` carried no
   request id, so two `interactive_rebase` requests that completed out of order left the
   older editor open (`open_rebase` closes the diff, the conflict editor and the file view,
   and replaces `rebase`, for any non-empty `Ok`). `interactive_rebase` now advances
   `RepoTab::rebase_commits_request` and the reply carries it; `open_rebase` drops a reply for an
   earlier request, whether it would have opened the editor or set `status` (an empty list
   or an `Err`). Running the rebase is still guarded on its own: `run_rebase` and
   `rebase_ready` check the editor id, `checked_out_ref` and `HEAD`
   (`direct_tests/rebase_read_tests.rs`). The read sets no busy flag, so a suspend, which
   loses the reply with the old channel, has nothing to release.
10. **Fixed: the identity had no witness.** Both `Msg::Identity` and `take_loaded` overwrote
    `RepoTab::identity`, so the last reply to arrive won: a reload that started before a
    profile change and answered after its `reload_identity` put the old author back.
    `reload_identity` now numbers its reads (`RepoTab::identity_requests`) and a reload
    carries the number reached when it started. `RepoTab::identity_read` keeps the number
    the identity shown is as new as: an identity read applies only when it is newer, and a
    reload's identity only when no identity read was asked for after it started
    (`direct_tests/identity_read_tests.rs`).
11. **Fixed: a failed resume reload lost the place.** `loaded` called `reopen_after_resume`
    after an `Err` too. `index` was empty at that point, so `resume_select` was used up
    without being restored, while `resume_diff` was reopened. `loaded` now calls it only
    after a reload that succeeded, so after a failed one the selection and the diff wait for
    the next reload that does, and a suspend in between keeps them (`a_failed_read_after_resuming_keeps_the_place_for_the_next_read`).
12. **Fixed: a late answer replaced the dialog open by then.** A tab shows one dialog, and
    these opened theirs over whatever was open when they answered: the sign-off fix, the
    commits a checkout would leave behind, the fork rebase plan, the unused fork remotes, the
    fence's confirmation, a sign-in (after an operation, a release step or a rejected
    account), a blocked checkout, a tag's deletion and the empty first commit on another
    machine, Gerrit's review for a Push that waited, and the review of an undo with a push in
    it. They now ask `RepoTab::may_open_late` (`ask_to_sign_in` for a sign-in) and, with
    a dialog open, leave it alone and say that nothing was started. None of them waits for
    that dialog to close: what it was going to ask about may have changed by then. The review
    of a push that follows an operation does wait (`follow_with_push`): that operation is
    done, so asking for it again would not push, and the review reads the repository anew.
    The same way, a worktree setup recipe that is saved closes only the dialog that waits for
    it, and a mutation of the Repository tools dialog retires that dialog before its end is
    handled, so that a sign-in it needs can open.
    A clone that fails shows its form again only while no other clone form is open.

### Not covered

- WSL repositories are not exercised by these tests: the machines CI runs on have no WSL
  distribution. The poller and the lost-connection tests use stand-ins that do not depend on
  the transport. SSH is covered by CI's job against a real OpenSSH server.

### Existing coverage

Stale, late, retire and suspend behaviour is tested in these modules:

- Reload and status: `repo::tests` (`an_older_read_of_the_working_tree_does_not_replace_a_newer_one`,
  `an_older_diff_answer_does_not_replace_a_newer_one`) and `repo::tests::request_lifetimes`
  (`rapid_reloads_finish_and_coalesce`, `closing_a_tab_stops_its_background_child`,
  `feature_failure_continuation_runs_when_a_queued_job_is_cancelled`).
- Lost jobs: `repo::tests::lost_jobs` (status, diff and an operation's check before it
  starts), `repo::ci_view::act_tests`, `repo::pr_review::settling_tests` and
  `repo::issue_work::tests::lost_answers`, which also covers a suspend.
- Races: `repo::tests::race_tests` (a refused sign-in during a reload, a machine lost with
  reads on their way, two tabs of one repository, a tab closed during its operation),
  `repo::ci_status::worktree_switch_reads` (answers across park and show),
  `repo::tests::refresh_stress` (hundreds of refreshes, with a bound on the jobs of a tab; the
  process service bounds what runs at once) and `repo::running::operation_admission` (starters
  look at the operation slot).
- Watching: `repo::watch::setup_tests` (a superseded setup) and
  `repo::watch_remote::poller_tests` (one look at a time, cancellation in the queue and while
  running, a look that outlives its poller).
- Lifecycle: `repo::lifecycle::tests` (`direct_tests/lifecycle_tests.rs`: suspension of
  prefetch, file-view slots and private readers, resume, `a_watcher_from_before_is_dropped`)
  and `repo::lifecycle::resume_failure_tests` (a failed reload after resuming).
- Identity: `repo::load::identity_read_tests` (`an_older_identity_read_answering_last_does_not_replace_a_newer_one`,
  `a_reload_and_an_identity_read_show_whichever_was_asked_for_last`).
- Diffs: `repo::diff::structural::tests` (`stale_answers_cannot_replace_a_newer_diff_or_read`,
  `closing_tab_cancels_preparation_and_tool_and_prevents_later_effects`) and
  `repo::diff::encrypted::tests` (`close_reload_drop_and_late_answers_discard_private_results`).
- Selection, navigation and detail: `repo::commit_changes` (`link_tests`, `selection_tests`),
  `repo::navigation::restoration_tests`, `repo::navigate::target::tests`,
  `repo::detail::extras::tests` (`answers_for_another_commit_are_dropped`),
  `repo::keyboard::tests::focus_and_targets` (`stale_status_path_diff_and_conflict_targets_never_execute`).
- File view: `repo::file_view::{tests, tests_probes, tests_reload}`.
- Conflicts and rewrites: `repo::conflict::tests` (`results_for_an_earlier_editor_are_not_taken`),
  `repo::conflict::answer_tests` (solver and save answers by editor),
  `repo::rewrite::tests` (`direct_tests/rewrite_tests.rs`) and `repo::rewrite::read_tests`
  (`direct_tests/rebase_read_tests.rs`: `an_older_read_answering_last_does_not_replace_the_newer_editor`).
- Forge: `repo::load::tests` (`an_older_list_of_pull_requests_answering_last_is_dropped`),
  `repo::forge_selection::tests` (`forge_selection_tests.rs`), `repo::ci_status` (`statuses_asked_of_the_project_before_are_dropped`,
  `a_ci_read_lost_to_a_suspend_is_asked_again_after_resuming`),
  `repo::ci_view::act_tests` (`an_older_views_answer_leaves_the_newer_views_action_running`),
  `repo::pr_view::stale_tests` (older `PrDetails` and `PrFiles`, answered or failed, arriving
  before or after a newer `load_pr`, or for a page no longer shown, never replace the newer
  read, which still applies), `repo::ci_view::stale_tests` (older `CiRuns`, `CiJobs` and
  `CiLog` answers after a reload, another run picked, or the log hidden and shown again),
  `repo::https_recovery`, and `repo::issue_work::tests::forge_identity`.
- Feature readers: `repo::commit_search::tests`, `repo::cochange_owner::{requests, lifecycle_tests}`
  (with the request numbers running out), `repo::working_drafts::tests`,
  `repo::repository_tools::lifetime_checks` (on a real tab),
  `repo::repository_tools::lifecycle::tests`, `repo::repository_tools::owner` tests (`owner_tests.rs`),
  `repo::repository_tools::deferred::request_tests`, `repo::history_reader::tests`
  and `repo::saved_views::reader::tests`.
- Processes and jobs: `tasks::tests`, `processes::tests`, `remote::shell::tests`,
  `repo::running::tests`, `repo::ssh_setup::tests` and `repo::terminals::tests`.
