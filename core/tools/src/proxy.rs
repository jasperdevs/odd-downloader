//! Which proxy leads to an address: first what the environment says, then what the system says, in the order of .NET.

use std::net::IpAddr;
use url::Url;

/// The address of the proxy, like "http://proxy.example:8080", or None for the direct way.
pub(crate) fn find(to: &Url) -> Option<String> {
    match Environment::read(|name| std::env::var(name).ok().filter(|v| !v.is_empty())) {
        Some(environment) => environment.proxy(to),
        None => system(to),
    }
}

/// `https_proxy`, `http_proxy`, `all_proxy` and `no_proxy`.
pub(crate) struct Environment {
    http: Option<String>,
    https: Option<String>,
    not: Vec<String>,
}

impl Environment {
    pub(crate) fn read(get: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let either = |small: &str| get(small).or_else(|| get(&small.to_uppercase()));
        // Behind a web server HTTP_PROXY can come from a visitor.
        let http =
            get("http_proxy").or_else(|| get("GATEWAY_INTERFACE").is_none().then(|| get("HTTP_PROXY")).flatten());
        let all = either("all_proxy");
        let http = http.or_else(|| all.clone()).map(|p| with_scheme(&p));
        let https = either("https_proxy").or(all).map(|p| with_scheme(&p));
        if http.is_none() && https.is_none() {
            return None;
        }
        let not = either("no_proxy").unwrap_or_default();
        let not = not.split(',').map(|n| n.trim().to_lowercase()).filter(|n| !n.is_empty()).collect();
        Some(Self { http, https, not })
    }

    pub(crate) fn proxy(&self, to: &Url) -> Option<String> {
        let host = to.host_str()?;
        // ".example.com" is that site and everything below it.
        let passed = self.not.iter().any(|not| match not.strip_prefix('.') {
            Some(site) => host == site || host.ends_with(not.as_str()),
            None => host == not,
        });
        if passed { None } else { if to.scheme() == "https" { &self.https } else { &self.http }.clone() }
    }
}

fn with_scheme(proxy: &str) -> String {
    let proxy = proxy.trim();
    if proxy.contains("://") { proxy.to_owned() } else { format!("http://{proxy}") }
}

/// Of "proxy:80" or "http=one:80;https=two:80" the one for this address.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn from_list(list: &str, scheme: &str) -> Option<String> {
    let parts = || list.split([';', ' ', '\t', '\r', '\n']).filter(|p| !p.is_empty());
    let named = |name: &str| {
        parts().find_map(|p| p.split_once('=').filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, proxy)| proxy))
    };
    let all = parts().find(|p| !p.contains('=')).map(with_scheme);
    let socks = || named("socks").map(|p| if p.contains("://") { p.to_owned() } else { format!("socks4://{p}") });
    named(scheme).map(with_scheme).or(all).or_else(socks)
}

/// Whether this address goes the direct way, by a list of the system: "*.example.com;10.*;<local>".
#[cfg_attr(not(any(windows, target_vendor = "apple")), allow(dead_code))]
pub(crate) fn is_passed<'a>(mut rules: impl Iterator<Item = &'a str>, to: &Url) -> bool {
    let Some(host) = to.host_str() else { return true };
    let bare = host.trim_matches(['[', ']']);
    let address = bare.parse::<IpAddr>().ok();
    rules.any(|rule| {
        let rule = rule.trim().to_lowercase();
        if rule == "<local>" {
            return bare == "localhost" || address.map_or(!bare.contains('.'), |a| a.is_loopback());
        }
        let rule = rule.split_once("://").map_or(rule.as_str(), |(_, rest)| rest);
        !rule.is_empty() && fits(rule.as_bytes(), bare.as_bytes())
    })
}

/// "*" stands for anything.
fn fits(rule: &[u8], text: &[u8]) -> bool {
    match rule.split_first() {
        None => text.is_empty(),
        Some((b'*', rest)) => (0..=text.len()).any(|skip| fits(rest, &text[skip..])),
        Some((letter, rest)) => text.split_first().is_some_and(|(first, text)| first == letter && fits(rest, text)),
    }
}

#[cfg(windows)]
fn system(to: &Url) -> Option<String> {
    let settings = windows::Settings::read()?;
    // Nobody's script has to say how to reach this computer itself.
    if !is_passed(["<local>"].into_iter(), to)
        && let Some(answer) = settings.automatic(to)
    {
        return answer;
    }
    let list = settings.proxy.as_deref()?;
    let passed = settings.passed.as_deref().unwrap_or_default();
    if is_passed(passed.split([';', ' ', '\t', '\r', '\n']), to) { None } else { from_list(list, to.scheme()) }
}

#[cfg(windows)]
mod windows {
    use super::from_list;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    use url::Url;
    use windows_sys::Win32::Foundation::{GetLastError, GlobalFree};
    use windows_sys::Win32::Networking::WinHttp::*;

    pub(super) struct Settings {
        find: bool,
        script: Option<String>,
        pub(super) proxy: Option<String>,
        pub(super) passed: Option<String>,
    }

    /// Takes over a text that Windows made.
    fn take(text: *mut u16) -> Option<String> {
        if text.is_null() {
            return None;
        }
        // SAFETY: Windows gave a text that ends with a zero, and it is ours to free.
        let answer = unsafe {
            let length = (0..).take_while(|&i| *text.add(i) != 0).count();
            let answer = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
            GlobalFree(text.cast());
            answer
        };
        Some(answer).filter(|a| !a.is_empty())
    }

    impl Settings {
        pub(super) fn read() -> Option<Self> {
            // SAFETY: it holds only numbers and pointers, for which zero is allowed.
            let mut read: WINHTTP_CURRENT_USER_IE_PROXY_CONFIG = unsafe { std::mem::zeroed() };
            // SAFETY: the place lives through the call.
            if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut read) } == 0 {
                return None;
            }
            Some(Self {
                find: read.fAutoDetect != 0,
                script: take(read.lpszAutoConfigUrl),
                proxy: take(read.lpszProxy),
                passed: take(read.lpszProxyBypass),
            })
        }

        /// What the script of the network says, or None when there is no script or no answer.
        pub(super) fn automatic(&self, to: &Url) -> Option<Option<String>> {
            /// Looking for a script takes seconds in a network that has none, so not every time.
            static NOT_FOUND: Mutex<Option<Instant>> = Mutex::new(None);
            let not_found = || NOT_FOUND.lock().unwrap_or_else(|e| e.into_inner());
            if self.script.is_none() {
                let lately = not_found().is_some_and(|at| at.elapsed() < Duration::from_secs(120));
                if !self.find || lately {
                    return None;
                }
            }
            let answer = ask(self.script.as_deref(), to);
            if self.script.is_none() {
                *not_found() = answer.is_none().then(Instant::now);
            }
            answer
        }
    }

    fn ask(script: Option<&str>, to: &Url) -> Option<Option<String>> {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
        let script = script.map(wide);
        let to_wide = wide(to.as_str());
        let direct = WINHTTP_ACCESS_TYPE_NO_PROXY;
        // SAFETY: null is allowed for all of the texts.
        let session = unsafe { WinHttpOpen(std::ptr::null(), direct, std::ptr::null(), std::ptr::null(), 0) };
        if session.is_null() {
            return None;
        }
        // SAFETY: it holds only numbers and pointers, for which zero is allowed.
        let mut how: WINHTTP_AUTOPROXY_OPTIONS = unsafe { std::mem::zeroed() };
        match &script {
            Some(script) => {
                how.dwFlags = WINHTTP_AUTOPROXY_CONFIG_URL;
                how.lpszAutoConfigUrl = script.as_ptr();
            }
            None => {
                how.dwFlags = WINHTTP_AUTOPROXY_AUTO_DETECT;
                how.dwAutoDetectFlags = WINHTTP_AUTO_DETECT_TYPE_DHCP | WINHTTP_AUTO_DETECT_TYPE_DNS_A;
            }
        }
        // SAFETY: as above.
        let mut found: WINHTTP_PROXY_INFO = unsafe { std::mem::zeroed() };
        let mut get = || {
            // SAFETY: the texts and both places live through the call.
            unsafe { WinHttpGetProxyForUrl(session, to_wide.as_ptr(), &mut how, &mut found) != 0 }
        };
        // SAFETY: only reads a number of this thread.
        let done = get()
            || (unsafe { GetLastError() } == ERROR_WINHTTP_LOGIN_FAILURE && {
                how.fAutoLogonIfChallenged = 1;
                // SAFETY: the texts and both places live through the call.
                unsafe { WinHttpGetProxyForUrl(session, to_wide.as_ptr(), &mut how, &mut found) != 0 }
            });
        // SAFETY: it was opened above, and is used no more.
        unsafe { WinHttpCloseHandle(session) };
        let (proxy, _) = (take(found.lpszProxy), take(found.lpszProxyBypass));
        done.then(|| proxy.filter(|_| found.dwAccessType != direct).and_then(|list| from_list(&list, to.scheme())))
    }
}

/// The settings of the Mac, from its own tool. A script of the network is not covered.
#[cfg(target_vendor = "apple")]
fn system(to: &Url) -> Option<String> {
    use std::process::{Command, Stdio};
    let told =
        Command::new("/usr/sbin/scutil").arg("--proxy").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    from_mac(&String::from_utf8_lossy(&told.stdout), to)
}

#[cfg(any(target_vendor = "apple", test))]
pub(crate) fn from_mac(told: &str, to: &Url) -> Option<String> {
    let lines = || told.lines().filter_map(|l| l.trim().split_once(" : "));
    let value = |name: &str| lines().find(|(n, _)| *n == name).map(|(_, v)| v.trim());
    // The numbered lines are the sites that are left out.
    let mut passed: Vec<&str> = lines().filter(|(n, _)| n.parse::<u32>().is_ok()).map(|(_, v)| v.trim()).collect();
    if value("ExcludeSimpleHostnames") == Some("1") {
        passed.push("<local>");
    }
    if is_passed(passed.into_iter(), to) {
        return None;
    }
    let one = |kind: &str, scheme: &str| {
        let on = value(&format!("{kind}Enable")) == Some("1");
        let (host, port) = (value(&format!("{kind}Proxy"))?, value(&format!("{kind}Port")));
        on.then(|| format!("{scheme}://{host}{}", port.map(|p| format!(":{p}")).unwrap_or_default()))
    };
    one(if to.scheme() == "https" { "HTTPS" } else { "HTTP" }, "http").or_else(|| one("SOCKS", "socks5"))
}

#[cfg(not(any(windows, target_vendor = "apple")))]
fn system(_to: &Url) -> Option<String> {
    None
}
