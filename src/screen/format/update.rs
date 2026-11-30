use crate::{
    dialogs::{save_epub, select_epub, select_translated_folder},
    epub::{DocBuilder, FormatPage},
    error::{Error, Result, TaskExt as _},
    page::TOC_PAGE_PREFIX,
    screen::format::Format,
};
use gpui_kit::{AppContext as _, ClickEvent, Context, ExternalPaths, Image, ImageFormat, Window};
use rbook::Epub;
use smol::{
    fs::{self, read_dir, read_to_string},
    stream::StreamExt,
};
use std::{
    collections::HashSet,
    io::Cursor,
    mem,
    path::{Path, PathBuf},
    sync::Arc,
};

impl Format {
    pub fn select_epub(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            if let Some(handle) = select_epub().await {
                let buffer = handle.read().await;
                let epub = cx
                    .background_spawn(async { Epub::read(Cursor::new(buffer)) })
                    .await?;

                this.update_in(cx, |this, window, cx| {
                    this.set_epub(handle.path(), epub, window, cx)?;
                    cx.notify();
                    Ok::<_, Error>(())
                })??;
            }
            Ok(())
        })
        .detach_and_prompt_err("Failed to open epub", window, cx);
    }

    pub fn on_drop_epub(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.paths().len() != 1 {
            return;
        }
        if let Some(path) = paths.paths().first().cloned()
            && path.is_file()
            && path.extension().is_some_and(|p| p == "epub")
        {
            cx.spawn_in(window, async move |this, cx| {
                let buffer = fs::read(&path).await?;
                let epub = cx
                    .background_spawn(async { Epub::read(Cursor::new(buffer)) })
                    .await?;

                this.update_in(cx, |this, window, cx| {
                    this.set_epub(path, epub, window, cx)?;
                    cx.notify();
                    Ok::<_, Error>(())
                })??;
                Ok(())
            })
            .detach_and_prompt_err("Failed to load epub", window, cx);
        };
    }

    pub fn on_drop_folder(
        &mut self,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.paths().len() != 1 {
            return;
        }
        if let Some(path) = paths.paths().first().cloned()
            && path.is_dir()
        {
            cx.spawn(async move |this, cx| {
                let folder_path = path.clone();
                let pages = cx
                    .background_spawn(read_markdown_files(folder_path))
                    .await?;

                this.update(cx, |this, cx| {
                    let file_name = path.file_name().map_or_default(|s| s.to_string_lossy());
                    this.set_pages(file_name, pages);
                    cx.notify();
                })?;
                Ok(())
            })
            .detach_and_prompt_err("Failed to load markdown", window, cx);
        };
    }

    fn set_epub(
        &mut self,
        path: impl Into<PathBuf>,
        epub: Epub,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<()> {
        let path: PathBuf = path.into();

        self.cover = epub.manifest().cover_image().and_then(|e| {
            let mime_type = mime_guess::from_ext(e.href().extension()?).first_raw()?;
            let format = ImageFormat::from_mime_type(mime_type)?;
            Some(Arc::new(Image::from_bytes(format, e.read_bytes().ok()?)))
        });
        self.set_title(&path, window, cx);
        self.set_authors(&epub, window, cx);

        self.epub_path = Some(path);
        self.epub = Some(epub);
        Ok(())
    }

    fn set_title(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let title = path
            .file_prefix()
            .map_or_default(|e| e.to_string_lossy().to_string());
        self.inputs
            .title
            .update(cx, |this, cx| this.set_value(title.clone(), window, cx));
        self.metadata.title = title;
    }

    fn set_authors(&mut self, epub: &Epub, window: &mut Window, cx: &mut Context<Self>) {
        let authors = epub
            .metadata()
            .creators()
            .map(|e| e.value())
            .collect::<Vec<_>>()
            .join(" & ");
        self.inputs
            .authors
            .update(cx, |this, cx| this.set_value(authors.clone(), window, cx));
        self.metadata.authors = authors;
    }

    pub fn select_folder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self
            .epub_path
            .as_ref()
            .and_then(|p| Some(p.parent()?.into()));
        cx.spawn(async |this, cx| {
            if let Some(handle) = select_translated_folder(dir).await {
                let folder_path = handle.path().to_path_buf();
                let pages = cx
                    .background_spawn(read_markdown_files(folder_path))
                    .await?;
                this.update(cx, |this, cx| {
                    this.set_pages(handle.file_name(), pages);
                    cx.notify();
                })?;
            }
            Ok(())
        })
        .detach_and_prompt_err("Failed to open source files", window, cx);
    }

    fn set_pages(&mut self, source_folder: impl Into<String>, pages: Vec<(PathBuf, String)>) {
        let (toc, pages): (Vec<_>, Vec<_>) = pages
            .into_iter()
            .map(FormatPage::from)
            .partition(|p| p.file_stem().is_some_and(|s| s == TOC_PAGE_PREFIX));
        self.toc = toc.into_iter().next().map(|p| p.content);
        self.pages = pages;
        self.source_folder = Some(source_folder.into());
    }

    pub fn build_epub(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let builder = self.get_build_content();
        self.inputs.clear(window, cx);
        cx.notify();

        cx.spawn(async |_, cx| {
            let (content, file_name) = cx.background_spawn(async move { builder?.build() }).await?;
            if let Some(handle) = save_epub(file_name).await {
                handle.write(&content).await?
            }

            Ok(())
        })
        .detach_and_prompt_err("Failed to build epub", window, cx);
    }

    pub fn get_build_content(&mut self) -> Result<DocBuilder> {
        self.validate_epub()?;
        let epub = self
            .epub
            .take()
            .ok_or(Error::BuildError("Epub not found".to_string()))?;
        let pages = mem::take(&mut self.pages);
        let toc = self.toc.take();
        let name = self
            .epub_path
            .take()
            .and_then(|e| Some(e.file_name()?.to_string_lossy().to_string()))
            .unwrap_or_default();
        let metadata = mem::take(&mut self.metadata);

        self.source_folder = None;
        self.cover = None;

        Ok(DocBuilder::new(epub, name, pages, toc, metadata))
    }

    /// Checks that every translated page has a matching file (by stem) in the epub manifest.
    pub fn validate_epub(&self) -> Result<()> {
        let Some(epub) = &self.epub else {
            return Ok(());
        };

        let manifest_stems: HashSet<String> = epub
            .manifest()
            .into_iter()
            .filter_map(|entry| {
                let name = entry.href().name().decode();
                Some(Path::new(name.as_ref()).file_stem()?.to_str()?.to_owned())
            })
            .collect();

        let missing: Vec<_> = self
            .pages
            .iter()
            .filter_map(FormatPage::file_stem)
            .filter(|stem| !manifest_stems.contains(stem.as_ref()))
            .collect();

        if missing.is_empty() {
            Ok(())
        } else {
            Err(Error::BuildError(format!(
                "Invalid translation files found: {}",
                missing.join(", ")
            )))
        }
    }
}

async fn read_markdown_files(folder_path: impl AsRef<Path>) -> Result<Vec<(PathBuf, String)>> {
    let mut paths = read_dir(&folder_path).await?;
    let mut pages = Vec::new();
    while let Some(entry) = paths.next().await {
        let path = entry?.path();
        if path.is_file() && path.extension().is_some_and(|e| e == "md") {
            let content = read_to_string(&path).await?;
            pages.push((path, content));
        }
    }
    Ok(pages)
}
