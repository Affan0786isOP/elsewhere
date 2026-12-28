//! What a site is called, for a favorite kept with no name: "Gmail" rather than "mail.google.com".

use super::display_address;

/// The sites whose name is not in their address.
const KNOWN: [(&str, &str); 52] = [
    ("youtube.com", "YouTube"),
    ("m.youtube.com", "YouTube"),
    ("music.youtube.com", "YouTube Music"),
    ("studio.youtube.com", "YouTube Studio"),
    ("mail.google.com", "Gmail"),
    ("teams.microsoft.com", "Microsoft Teams"),
    ("teams.live.com", "Microsoft Teams"),
    ("outlook.live.com", "Outlook"),
    ("outlook.office.com", "Outlook"),
    ("onedrive.live.com", "OneDrive"),
    ("chatgpt.com", "ChatGPT"),
    ("chat.openai.com", "ChatGPT"),
    ("openai.com", "OpenAI"),
    ("gemini.google.com", "Gemini"),
    ("jules.google.com", "Jules"),
    ("aistudio.google.com", "Google AI Studio"),
    ("console.firebase.google.com", "Firebase Console"),
    ("console.cloud.google.com", "Google Cloud"),
    ("notebooklm.google.com", "NotebookLM"),
    ("notebook.google.com", "NotebookLM"),
    ("familylink.google.com", "Google Family Link"),
    ("chromewebstore.google.com", "Chrome Web Store"),
    ("play.google.com", "Google Play"),
    ("spaces.w3schools.com", "W3Schools Spaces"),
    ("w3schools.com", "W3Schools"),
    ("quillbot.com", "QuillBot"),
    ("ilovepdf.com", "iLovePDF"),
    ("systemrequirementslab.com", "System Requirements Lab"),
    ("nexttoppers.com", "Next Toppers"),
    ("github.com", "GitHub"),
    ("gist.github.com", "GitHub Gist"),
    ("gitlab.com", "GitLab"),
    ("stackoverflow.com", "Stack Overflow"),
    ("linkedin.com", "LinkedIn"),
    ("whatsapp.com", "WhatsApp"),
    ("web.whatsapp.com", "WhatsApp"),
    ("tiktok.com", "TikTok"),
    ("x.com", "X"),
    ("t.me", "Telegram"),
    ("web.telegram.org", "Telegram"),
    ("soundcloud.com", "SoundCloud"),
    ("open.spotify.com", "Spotify"),
    ("primevideo.com", "Prime Video"),
    ("paypal.com", "PayPal"),
    ("ebay.com", "eBay"),
    ("imdb.com", "IMDb"),
    ("codepen.io", "CodePen"),
    ("leetcode.com", "LeetCode"),
    ("deviantart.com", "DeviantArt"),
    ("huggingface.co", "Hugging Face"),
    ("khanacademy.org", "Khan Academy"),
    ("hotstar.com", "JioHotstar"),
];

/// The first names of a host that say nothing of the site.
const PLAIN: [&str; 7] = ["www", "app", "web", "m", "my", "login", "accounts"];
/// What comes before the country in "example.co.uk".
const SECOND: [&str; 8] = ["co", "com", "org", "net", "gov", "ac", "edu", "nic"];

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// The name of the site at `url`; its address where it has none to give.
pub fn site_name(url: &str) -> String {
    let host = display_address(url);
    if let Some((_, name)) = KNOWN.iter().find(|(known, _)| host.eq_ignore_ascii_case(known)) {
        return (*name).to_string();
    }
    let http = url.starts_with("http://") || url.starts_with("https://");
    let bare = host.split(':').next().unwrap_or_default().to_ascii_lowercase();
    let parts: Vec<&str> = bare.split('.').collect();
    let number = bare.chars().all(|c| c.is_ascii_digit() || c == '.');
    if !http || number || bare.starts_with('[') || bare.contains("xn--") || parts.len() < 2 || parts.iter().any(|part| part.is_empty()) {
        return host;
    }
    let end = if parts.len() > 2 && parts[parts.len() - 1].len() == 2 && SECOND.contains(&parts[parts.len() - 2]) { 2 } else { 1 };
    let site = capital(parts[parts.len() - end - 1]);
    let before: Vec<String> = parts[..parts.len() - end - 1].iter().filter(|part| !PLAIN.contains(part)).rev().map(|part| capital(part)).collect();
    if before.is_empty() { site } else { format!("{site} {}", before.join(" ")) }
}

#[cfg(test)]
mod tests {
    use super::site_name;

    #[test]
    fn a_site_is_called_by_its_name() {
        for (url, name) in [
            ("https://www.youtube.com/", "YouTube"),
            ("https://www.instagram.com/", "Instagram"),
            ("https://mail.google.com/mail/u/0", "Gmail"),
            ("https://docs.google.com/document/d/1", "Google Docs"),
            ("https://drive.google.com/", "Google Drive"),
            ("https://claude.ai/new", "Claude"),
            ("https://web.example.co.uk/a", "Example"),
            ("https://news.bbc.co.uk", "Bbc News"),
            ("http://localhost:8080/", "localhost:8080"),
            ("http://192.168.0.1/admin", "192.168.0.1"),
        ] {
            assert_eq!(site_name(url), name, "{url}");
        }
    }
}
