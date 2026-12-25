# Definitions and references of a name at an exact revision (#173 item 7).

symbol-nav-title = Symbol at a revision
symbol-nav-close = Close
symbol-nav-palette = Go to symbol at a revision…
symbol-nav-revision = Revision
symbol-nav-name = Name
symbol-nav-find = Find
symbol-nav-cancel = Cancel
symbol-nav-inferred = Inferred: names are matched by the syntax of this commit's files, not resolved by a compiler. The working tree is not read.
symbol-nav-covered = Finish or close the editor that is open first
symbol-nav-stopped = The search was stopped.

# The right-click menu of lines of code.
symbol-nav-definition = Go to definition
symbol-nav-references = Find references
symbol-nav-definition-of = Go to definition of “{ $name }”
symbol-nav-references-of = Find references to “{ $name }”
symbol-nav-no-word = Right-click a name to follow it
symbol-nav-uncommitted = Only for committed versions: this one isn't in a commit

# Why a name can't be followed.
symbol-nav-disabled = This build has no source parsers. Enable the symbol-history feature to follow names.
symbol-nav-unsupported = { $path }: names can't be followed in this language. Supported: { $languages }.
symbol-nav-not-a-word = Type one name, such as read_header.
symbol-nav-not-a-name = “{ $name }” is not a name here: it is a word of the language, a label or a lifetime.
symbol-nav-no-revision = There is no commit “{ $rev }” in this repository.
symbol-nav-no-tree = The files of { $rev } are not in this clone.

# Where the answer is from.
symbol-nav-at = At { $rev }
symbol-nav-at-new = After the change, at { $rev }
symbol-nav-at-old = Before the change, at { $rev }
symbol-nav-swap = Look at { $rev }
symbol-nav-swap-hint = Search the other side of the change
symbol-nav-definitions = Definitions ({ $count })
symbol-nav-references-count = References ({ $count })
symbol-nav-local = A variable or parameter of { $function }: only its uses there are listed.
symbol-nav-local-unnamed = A variable or parameter of the code around it: only its uses there are listed.

# What was not covered.
symbol-nav-read = { $count ->
        [one] { $count } file parsed
       *[other] { $count } files parsed
    }
symbol-nav-limits = { $read } · { $count ->
        [0] what is not listed
        [one] { $count } file not fully analysed
       *[other] { $count } files not fully analysed
    }
symbol-nav-beyond = { $count ->
        [one] { $count } more file may have the name and was not read: there are too many.
       *[other] { $count } more files may have the name and were not read: there are too many.
    }
symbol-nav-cut = { $count ->
        [one] { $count } more occurrence is not listed: there are too many.
       *[other] { $count } more occurrences are not listed: there are too many.
    }
symbol-nav-shadowed = { $count ->
        [one] { $count } use is a local variable or parameter of the same name.
       *[other] { $count } uses are local variables or parameters of the same name.
    }
symbol-nav-in-text = { $count ->
        [one] { $count } occurrence is in a comment, a string or a macro's text.
       *[other] { $count } occurrences are in comments, strings or the text of macros.
    }
symbol-nav-too-big = over 1 MiB: not read
symbol-nav-not-text = not UTF-8: not read
symbol-nav-odd-path = its path isn't plain UTF-8 text: not read
symbol-nav-missing-object = not in this clone
symbol-nav-not-parsed = took too long to parse
symbol-nav-broken = syntax errors: something may be missed
symbol-nav-other-language = { $count ->
        [one] another language, text on { $count } line: not analysed
       *[other] another language, text on { $count } lines: not analysed
    }
symbol-nav-more-files = { $count ->
        [one] and { $count } more file
       *[other] and { $count } more files
    }

# Definitions.
symbol-nav-kind-function = function
symbol-nav-kind-declaration = declaration
symbol-nav-kind-type = type
symbol-nav-kind-alias = type alias
symbol-nav-kind-constant = constant
symbol-nav-kind-variable = variable
symbol-nav-kind-field = field
symbol-nav-kind-member = enum member
symbol-nav-kind-module = module
symbol-nav-kind-macro = macro
symbol-nav-kind-local = local
symbol-nav-none = No definition of this name found in this commit: it may come from a library, or be made in a way that isn't recognised.
symbol-nav-none-in = No definition of this name found in this commit's { $language } files: it may come from a library, or be made in a way that isn't recognised.
symbol-nav-every-language = Search every language
symbol-nav-none-partial = No definition found, but not every file with the name could be analysed.
symbol-nav-none-but = { $count ->
        [one] { $rev } has { $count } definition of it.
       *[other] { $rev } has { $count } definitions of it.
    }
symbol-nav-several = Several definitions have this name; the nearest file comes first.
symbol-nav-open = Open at { $rev }
symbol-nav-same = The same at { $rev }.
symbol-nav-changed = Reads differently at { $rev }.
symbol-nav-absent = Not defined at { $rev }.
symbol-nav-absent-partial = Not found at { $rev }, where not every file could be analysed.
symbol-nav-ambiguous = { $count ->
        [one] { $count } definition at { $rev } could be this one.
       *[other] { $count } definitions at { $rev } could be this one.
    }
symbol-nav-other-partial = Not every file there could be analysed: another definition may match better.
symbol-nav-was = There it is { $name } in { $path }.
symbol-nav-changes = Changes
symbol-nav-text = Text

# References.
symbol-nav-calls = Calls ({ $count })
symbol-nav-imports = Imports and exports ({ $count })
symbol-nav-uses = Other uses ({ $count })
symbol-nav-unused = No use of this name in this commit.
symbol-nav-unused-partial = No use found, but not every file with the name could be analysed.
