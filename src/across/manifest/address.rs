//! Remote URLs as a manifest may carry them, and whether two of them are one repository.

/// `url` as it can be given to someone else: without a password or token, and only when it
/// names another machine. A folder, a `file:` URL and a remote helper's own address (which can
/// name a command) are `None`.
pub(super) fn portable(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() || url.starts_with('-') || url.chars().any(char::is_control) {
        return None;
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return scp(url).then(|| url.to_owned());
    };
    let scheme = scheme.to_ascii_lowercase();
    let web = matches!(scheme.as_str(), "http" | "https");
    if !web && !matches!(scheme.as_str(), "ssh" | "git" | "git+ssh" | "ssh+git") {
        return None;
    }
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (user, host) = match authority.rsplit_once('@') {
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    // A password with a `/` in it puts the `@` after the host: such a URL is left out whole.
    if !plain_host(host) || path.contains('@') {
        return None;
    }
    // A web remote's query can carry a token; ssh has none, and `?` is part of its path.
    let path = if web {
        path.split(['?', '#']).next().unwrap_or_default()
    } else {
        path
    };
    let name = user
        .filter(|_| !web)
        .map(|user| user.split(':').next().unwrap_or(user));
    Some(match name.filter(|name| !name.is_empty()) {
        Some(name) => format!("{scheme}://{name}@{host}{path}"),
        None => format!("{scheme}://{host}{path}"),
    })
}

/// A host with, at most, a port in digits: anything else can be a part of a password.
fn plain_host(host: &str) -> bool {
    // An IPv6 address keeps its colons in brackets.
    let port = host.rsplit_once(']').map_or(host, |(_, rest)| rest);
    let port = port.split_once(':').map_or("", |(_, port)| port);
    !host.is_empty() && port.bytes().all(|b| b.is_ascii_digit())
}

/// `[user@]host:path` as its host and path; an IPv6 host keeps its colons in brackets.
fn split_scp(url: &str) -> Option<(&str, &str)> {
    let first = url.find(':')?;
    let at = if url[..first].contains('[') {
        url.find("]:")? + 1
    } else {
        first
    };
    Some((&url[..at], &url[at + 1..]))
}

/// `[user@]host:path`, as ssh takes it: not a drive (`C:\…`), a folder with a colon in it, or a
/// remote helper (`ext::…`).
fn scp(url: &str) -> bool {
    let Some((host, path)) = split_scp(url) else {
        return false;
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    host.len() > 1
        && !path.is_empty()
        && !path.starts_with(':')
        && !path.contains('@')
        && !url[..url.len() - path.len()].contains(['/', '\\', ' '])
}

/// Whether a configured URL is one as it stands: not a folder, nor a shorthand that
/// `url.<base>.insteadOf` makes one of (`gh:org/repo`).
pub(super) fn whole(url: &str) -> bool {
    let host = split_scp(url).map_or("", |(host, _)| host);
    url.contains("://") || (scp(url) && host.contains(['@', '.']))
}

fn relative(url: &str) -> bool {
    url.starts_with("./") || url.starts_with("../")
}

/// A submodule's URL: also one relative to its repository's, which names no machine. A query
/// can carry a token there too: such a one is left out whole.
pub(super) fn submodule(url: &str) -> Option<String> {
    if relative(url) {
        let plain = !url.contains(['?', '#']) && !url.chars().any(char::is_control);
        return plain.then(|| url.to_owned());
    }
    portable(url)
}

/// The submodule URL `url` of a repository that is at `base`, as git makes one of a relative one.
pub(super) fn joined(base: &str, url: &str) -> Option<String> {
    if !relative(url) {
        return Some(url.to_owned());
    }
    let (mut base, mut rest, mut between) = (base.trim_end_matches('/'), url, '/');
    loop {
        if let Some(after) = rest.strip_prefix("../") {
            let cut = base.rfind(['/', ':'])?;
            between = if base[cut..].starts_with(':') {
                ':'
            } else {
                '/'
            };
            (base, rest) = (&base[..cut], after);
        } else if let Some(after) = rest.strip_prefix("./") {
            rest = after;
        } else {
            return Some(format!("{base}{between}{rest}"));
        }
    }
}

/// What the URLs of one repository have in common, however it is reached: its host and path,
/// as every forge takes them in any case. Only a first guess at which repository to look in:
/// having the commit decides.
pub(super) fn key(url: &str) -> Option<String> {
    let url = portable(url)?.to_lowercase();
    let (authority, path) = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?,
        None => split_scp(&url)?,
    };
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    // The port says how it is reached. An IPv6 address keeps its colons in brackets.
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => host,
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    // SSH over the HTTPS port, and Azure DevOps, go by other names than on the web.
    let (host, path) = match host {
        "ssh.github.com" => ("github.com", path.to_owned()),
        "altssh.gitlab.com" => ("gitlab.com", path.to_owned()),
        "altssh.bitbucket.org" => ("bitbucket.org", path.to_owned()),
        "ssh.dev.azure.com" => ("dev.azure.com", path.replacen("v3/", "", 1)),
        "dev.azure.com" => (host, path.replacen("/_git/", "/", 1)),
        _ => (host, path.to_owned()),
    };
    (!path.is_empty()).then(|| format!("{host}/{path}"))
}
