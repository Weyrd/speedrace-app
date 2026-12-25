pub const BACKEND_URL: &str = match option_env!("BACKEND_URL") {
    Some(url) => url,
    None => "http://localhost:8080",
};

pub const LINK_SCHEME: &str = match option_env!("DEEP_LINK_SCHEME") {
    Some(scheme) => scheme,
    None => "speedrace",
};

pub const CLIENT_ID: &str = "tauri_desktop";

pub fn login_redirect() -> String {
    format!("{LINK_SCHEME}://auth/callback")
}

pub fn socket_url() -> String {
    format!("{}/ws/app", BACKEND_URL.replacen("http", "ws", 1))
}
