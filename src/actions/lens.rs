//! Google Lens search for the selection.
//!
//! No public API. Uploading with curl + opening the redirect url doesn't work,
//! results are tied to the session that uploaded the image (browser shows
//! "image unavailable"). So the browser has to upload it itself - we write a
//! small page with the image inlined that submits the same form lens does.

use crate::system;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const UPLOAD_URL: &str = "https://lens.google.com/v3/upload";

pub fn open(image: &Path) -> Result<(), String> {
    let png = std::fs::read(image).map_err(|e| e.to_string())?;
    let page = upload_page(&png, gtk::glib::real_time() / 1000);

    let dir = page_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    let path = dir.join("lens.html");
    std::fs::write(&path, page).map_err(|e| e.to_string())?;

    system::open_uri(&path.to_string_lossy());
    Ok(())
}

// flatpak brave can't read ~/.cache, /tmp works
fn page_dir() -> PathBuf {
    let user = gtk::glib::user_name();
    std::env::temp_dir().join(format!("circle-search-{}", user.to_string_lossy()))
}

fn upload_page(png: &[u8], timestamp_ms: i64) -> String {
    let data = gtk::glib::base64_encode(png);
    format!(
        r#"<!DOCTYPE html>
<meta charset="utf-8">
<title>Google Lens</title>
<style>
  body {{ margin: 0; height: 100vh; display: grid; place-items: center;
         background: #202124; color: #bbb; font: 16px sans-serif; }}
</style>
<body>
<p>Wysyłanie do Google Lens…</p>
<form id="upload" method="POST" enctype="multipart/form-data"
      action="{UPLOAD_URL}?hl=pl&ep=ccm&st={timestamp_ms}">
  <input type="file" name="encoded_image" hidden>
</form>
<script>
  const bytes = Uint8Array.from(atob("{data}"), c => c.charCodeAt(0));
  const files = new DataTransfer();
  files.items.add(new File([bytes], "image.png", {{ type: "image/png" }}));
  const form = document.getElementById("upload");
  form.elements.encoded_image.files = files.files;
  form.submit();
</script>
</body>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_contains_image_and_form() {
        let page = upload_page(b"\x89PNG", 42);
        assert!(page.contains("iVBORw==")); // base64 of the PNG magic bytes
        assert!(page.contains(r#"name="encoded_image""#));
        assert!(page.contains("st=42"));
    }
}
