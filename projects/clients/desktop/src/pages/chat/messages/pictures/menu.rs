//! The menu a picture in the chat opens on a right click: save it where the user picks,
//! its own bytes under its own name, or copy it as a picture.

use std::{path::PathBuf, sync::Arc};

use anyhow::Context as _;
use gpui_kit::{
    component::menu::{ContextMenuExt, PopupMenuItem},
    *,
};

use crate::workspace::Workspace;

/// Where a picture's bytes are: a file of the pictures folder, or held already.
#[derive(Clone)]
pub enum Bytes {
    File(PathBuf),
    Held(Arc<Image>),
}

impl Bytes {
    fn read(&self) -> anyhow::Result<Image> {
        match self {
            Self::Held(image) => Ok((**image).clone()),
            Self::File(path) => {
                let bytes = std::fs::read(path)
                    .with_context(|| format!("cannot read {}", path.display()))?;
                let format = format_of(&bytes).context("the picture's kind is not known")?;
                Ok(Image::from_bytes(format, bytes))
            }
        }
    }
}

/// `tile` with the menu on a right click. `name` is the file name the save offers; one
/// with no extension takes the one of the picture's kind.
pub fn with_menu(
    tile: Stateful<Div>,
    name: String,
    bytes: Bytes,
    cx: &mut Context<Workspace>,
) -> impl IntoElement {
    let workspace = cx.weak_entity();
    tile.context_menu(move |menu, _, _| {
        let (save, copy) = (workspace.clone(), workspace.clone());
        let (name, saved, copied) = (name.clone(), bytes.clone(), bytes.clone());
        menu.item(
            PopupMenuItem::new("Save As\u{2026}").on_click(move |_, _, cx| {
                let (name, bytes) = (name.clone(), saved.clone());
                let _ = save.update(cx, |ws, cx| ws.save_picture(name, bytes, cx));
            }),
        )
        .item(PopupMenuItem::new("Copy Image").on_click(move |_, _, cx| {
            let bytes = copied.clone();
            let _ = copy.update(cx, |ws, cx| match bytes.read() {
                Ok(image) => cx.write_to_clipboard(ClipboardItem::new_image(&image)),
                Err(error) => ws.fail(error, cx),
            });
        }))
    })
}

impl Workspace {
    /// Asks where to save a picture of the chat, then writes its bytes there unchanged.
    fn save_picture(&mut self, name: String, bytes: Bytes, cx: &mut Context<Self>) {
        let image = match bytes.read() {
            Ok(image) => image,
            Err(error) => return self.fail(error, cx),
        };
        let name = named(&name, image.format());
        let downloads = self.home.join("Downloads");
        let folder = if downloads.is_dir() {
            downloads
        } else {
            self.home.clone()
        };
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            let written = match chosen.await {
                Ok(Ok(Some(path))) => std::fs::write(&path, image.bytes())
                    .with_context(|| format!("cannot save the picture to {}", path.display())),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => Err(error),
            };
            if let Err(error) = written {
                let _ = this.update(cx, |ws, cx| ws.fail(error, cx));
            }
        })
        .detach();
    }
}

/// The kind of a picture by its first bytes.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    Some(match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png => ImageFormat::Png,
        image::ImageFormat::Jpeg => ImageFormat::Jpeg,
        image::ImageFormat::WebP => ImageFormat::Webp,
        image::ImageFormat::Gif => ImageFormat::Gif,
        image::ImageFormat::Bmp => ImageFormat::Bmp,
        image::ImageFormat::Tiff => ImageFormat::Tiff,
        image::ImageFormat::Ico => ImageFormat::Ico,
        _ => return None,
    })
}

/// `name` as a file name to save under: what a file name cannot hold left out, and the
/// extension of `format` added when it has none.
fn named(name: &str, format: ImageFormat) -> String {
    let clean: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "picture" } else { clean };
    if std::path::Path::new(clean).extension().is_some() {
        return clean.to_owned();
    }
    let extension = match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
        ImageFormat::Ico => "ico",
        ImageFormat::Pnm => "pnm",
    };
    format!("{clean}.{extension}")
}

#[cfg(test)]
mod tests {
    use gpui_kit::ImageFormat;

    use super::named;

    #[test]
    fn a_saved_picture_keeps_its_name_or_takes_its_kinds_extension() {
        assert_eq!(named("screenshot.png", ImageFormat::Png), "screenshot.png");
        assert_eq!(named("The plan: v2", ImageFormat::Jpeg), "The plan v2.jpg");
        assert_eq!(named(" / ", ImageFormat::Png), "picture.png");
    }
}
