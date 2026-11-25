use crate::{
    files::{CapturedFiles, capture_files},
    image::{CachedImage, CapturedImage, capture_image},
};
use anyhow::{Context, Result, bail};
use arboard::Clipboard;
#[cfg(target_os = "linux")]
use arboard::SetExtLinux;
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
const FILE_CACHE_VALIDATION_INTERVAL: Duration = Duration::from_secs(5);

#[cfg(any(target_os = "macos", test))]
const MACOS_IMAGE_TYPES: &[&str] = &[
    "public.tiff",
    "public.png",
    "public.jpeg",
    "com.compuserve.gif",
    "public.heic",
    "org.webmproject.webp",
    "com.microsoft.bmp",
];

#[cfg(any(target_os = "macos", test))]
const MACOS_FINDER_TYPES: &[&str] = &["com.apple.icns", "com.apple.finder.node"];

pub(crate) enum CapturedPayload {
    Text(String),
    Image(CapturedImage),
    Files(Arc<CapturedFiles>),
}

#[derive(Default)]
pub(crate) enum CaptureCache {
    #[default]
    Empty,
    Files {
        paths: Vec<PathBuf>,
        files: Arc<CapturedFiles>,
        valid_until: Instant,
    },
    Image(CachedImage),
}

pub(crate) fn capture_payload(
    clipboard: &mut Clipboard,
    cache: &mut CaptureCache,
) -> Result<Option<CapturedPayload>> {
    capture_payload_with(
        clipboard,
        cache,
        read_clipboard_file_list,
        |_| clipboard_prefers_image_over_single_file(),
        capture_files,
        capture_image,
        read_clipboard_text,
    )
}

fn capture_payload_with<S>(
    source: &mut S,
    cache: &mut CaptureCache,
    read_file_list: impl FnOnce(&mut S) -> Result<Vec<PathBuf>>,
    prefer_image_for_single_file: impl FnOnce(&mut S) -> bool,
    mut read_files: impl FnMut(&[PathBuf]) -> Result<CapturedFiles>,
    mut read_image: impl FnMut(&mut S, Option<&CachedImage>) -> Result<Option<CachedImage>>,
    read_text: impl FnOnce(&mut S) -> Result<Option<String>>,
) -> Result<Option<CapturedPayload>> {
    let paths = match read_file_list(source) {
        Ok(paths) => paths,
        Err(error) => {
            *cache = CaptureCache::Empty;
            return Err(error);
        }
    };
    if !paths.is_empty() {
        if let CaptureCache::Files {
            paths: cached_paths,
            files,
            valid_until,
        } = &*cache
            && *cached_paths == paths
            && *valid_until > Instant::now()
        {
            return Ok(Some(CapturedPayload::Files(files.clone())));
        }
        // 聊天软件复制图片常同时写入缓存文件路径与图像位图；优先读位图，
        // 避免缓存路径因沙盒权限不可读而报错，或在对端被当作普通文件粘贴。
        if paths.len() == 1
            && !paths[0].is_dir()
            && prefer_image_for_single_file(source)
            && let Some(image) = try_capture_image(source, cache, &mut read_image)?
        {
            return Ok(Some(CapturedPayload::Image(image)));
        }
        *cache = CaptureCache::Empty;
        let files = Arc::new(read_files(&paths)?);
        *cache = CaptureCache::Files {
            paths,
            files: files.clone(),
            valid_until: Instant::now() + FILE_CACHE_VALIDATION_INTERVAL,
        };
        return Ok(Some(CapturedPayload::Files(files)));
    }

    if let Some(image) = try_capture_image(source, cache, &mut read_image)? {
        return Ok(Some(CapturedPayload::Image(image)));
    }
    Ok(read_text(source)?.map(CapturedPayload::Text))
}

fn try_capture_image<S>(
    source: &mut S,
    cache: &mut CaptureCache,
    read_image: &mut impl FnMut(&mut S, Option<&CachedImage>) -> Result<Option<CachedImage>>,
) -> Result<Option<CapturedImage>> {
    let cached_image = match &*cache {
        CaptureCache::Image(image) => Some(image),
        _ => None,
    };
    match read_image(source, cached_image) {
        Ok(Some(cached)) => {
            let image = cached.image.clone();
            *cache = CaptureCache::Image(cached);
            Ok(Some(image))
        }
        Ok(None) => {
            *cache = CaptureCache::Empty;
            Ok(None)
        }
        Err(error) => {
            *cache = CaptureCache::Empty;
            Err(error)
        }
    }
}

fn read_clipboard_file_list(clipboard: &mut Clipboard) -> Result<Vec<PathBuf>> {
    match clipboard.get().file_list() {
        Ok(paths) => Ok(paths),
        Err(arboard::Error::ContentNotAvailable) => Ok(Vec::new()),
        Err(error) => Err(error).context(crate::i18n::tr("clipboard.read_files_failed")),
    }
}

fn read_clipboard_text(clipboard: &mut Clipboard) -> Result<Option<String>> {
    match clipboard.get_text() {
        Ok(text) if !text.is_empty() => Ok(Some(text)),
        Ok(_) | Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(error) => Err(error).context(crate::i18n::tr("clipboard.read_text_failed")),
    }
}

#[cfg(any(target_os = "macos", test))]
fn macos_items_prefer_image<I, J, S>(items: I) -> bool
where
    I: IntoIterator<Item = J>,
    J: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut has_image = false;
    for item_types in items {
        for ty in item_types {
            let ty = ty.as_ref();
            // Finder 复制文件会附带图标（com.apple.icns），系统会据此合成 TIFF；
            // 必须排除 Finder 条目，防止把文件图标误当图片发送。
            if MACOS_FINDER_TYPES.contains(&ty) {
                return false;
            }
            has_image |= MACOS_IMAGE_TYPES.contains(&ty);
        }
    }
    has_image
}

fn clipboard_prefers_image_over_single_file() -> bool {
    #[cfg(target_os = "macos")]
    {
        use objc2::rc::autoreleasepool;
        use objc2_app_kit::NSPasteboard;

        autoreleasepool(|_| {
            let pasteboard = NSPasteboard::generalPasteboard();
            let Some(items) = pasteboard.pasteboardItems() else {
                return false;
            };
            let item_types: Vec<Vec<String>> = items
                .iter()
                .map(|item| item.types().iter().map(|ty| ty.to_string()).collect())
                .collect();
            macos_items_prefer_image(&item_types)
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

pub(crate) fn set_file_list(clipboard: &mut Clipboard, paths: &[PathBuf]) -> Result<()> {
    #[cfg(windows)]
    clipboard
        .clear()
        .context(crate::i18n::tr("clipboard.clear_failed"))?;
    clipboard
        .set()
        .file_list(paths)
        .context(crate::i18n::tr("clipboard.write_files_failed"))?;
    Ok(())
}

/// 将已有文件和目录复制到系统剪贴板。
///
/// 写入前将路径解析为绝对路径。Linux 上会阻塞到其他应用替换剪贴板，
/// 以支持反复粘贴；终止进程可能使剪贴板内容失效。
pub fn copy_paths(paths: Vec<PathBuf>) -> Result<()> {
    let paths = normalize_copy_paths(paths)?;
    let mut clipboard = Clipboard::new().context(crate::i18n::tr("clipboard.unavailable"))?;
    #[cfg(target_os = "linux")]
    clipboard
        .set()
        .wait()
        .file_list(&paths)
        .context(crate::i18n::tr("clipboard.copy_paths_failed"))?;
    #[cfg(not(target_os = "linux"))]
    set_file_list(&mut clipboard, &paths)
        .context(crate::i18n::tr("clipboard.copy_paths_failed"))?;
    Ok(())
}

fn normalize_copy_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    if paths.is_empty() {
        crate::i18n::localized!(bail, "files.nothing_copied");
    }
    paths
        .into_iter()
        .map(|path| {
            let metadata = std::fs::metadata(&path).with_context(|| {
                crate::i18n::localized!(format, "clipboard.read_path_failed", path = path.display())
            })?;
            if !metadata.is_file() && !metadata.is_dir() {
                crate::i18n::localized!(bail, "clipboard.unsupported_path", path = path.display());
            }
            path.canonicalize().with_context(|| {
                crate::i18n::localized!(
                    format,
                    "clipboard.resolve_path_failed",
                    path = path.display()
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::test_cached_image;
    use anyhow::anyhow;
    use std::env;
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    use std::fs;

    fn test_files(identity: u64) -> CapturedFiles {
        CapturedFiles {
            entries: Vec::new(),
            identity,
            internal: false,
        }
    }

    struct StubClipboard {
        paths: Vec<PathBuf>,
        prefer_image: bool,
        prefer_image_calls: usize,
        image_calls: usize,
        saw_cached_image: Option<bool>,
        image_result: fn() -> Result<Option<CachedImage>>,
    }

    impl StubClipboard {
        fn new(
            paths: Vec<PathBuf>,
            prefer_image: bool,
            image_result: fn() -> Result<Option<CachedImage>>,
        ) -> Self {
            Self {
                paths,
                prefer_image,
                prefer_image_calls: 0,
                image_calls: 0,
                saw_cached_image: None,
                image_result,
            }
        }
    }

    fn capture_with_stub(
        stub: &mut StubClipboard,
        cache: &mut CaptureCache,
        read_files_calls: &mut usize,
    ) -> Result<Option<CapturedPayload>> {
        capture_payload_with(
            stub,
            cache,
            |s| Ok(s.paths.clone()),
            |s| {
                s.prefer_image_calls += 1;
                s.prefer_image
            },
            |_| {
                *read_files_calls += 1;
                Ok(test_files(42))
            },
            |s, cached| {
                s.image_calls += 1;
                s.saw_cached_image = Some(cached.is_some());
                (s.image_result)()
            },
            |_| panic!("存在文件路径时不应回退读取文本"),
        )
    }

    #[test]
    fn macos_chat_single_item_images_prefer_image() {
        // 微信 4.x（Qt）
        assert!(macos_items_prefer_image([&[
            "public.file-url",
            "com.trolltech.anymime.text--uri-list",
            "public.tiff",
            "com.trolltech.anymime.application--x-qt-image",
        ][..]]));
        // 企业微信
        assert!(macos_items_prefer_image([&[
            "dyn.ah62d4rv4gu8y6y4grf0gn5xbrzw1gydcr7u1e3cytf2gn",
            "public.file-url",
            "public.tiff",
            "dyn.ah62d4rv4gu8zsz4pnb3gw7xbsvwzauweqf4gcyxfsb11e7cpqz6u",
        ][..]]));
        // 飞书
        assert!(macos_items_prefer_image([&[
            "public.png",
            "dyn.ah62d4rv4gu8y6y4grf0gn5xbrzw1gydcr7u1e3cytf2gn",
            "public.file-url",
        ][..]]));
        // 其他单图格式（JPEG）
        assert!(macos_items_prefer_image([&[
            "public.file-url",
            "public.jpeg"
        ][..]]));
    }

    #[test]
    fn macos_telegram_multi_item_image_prefers_image() {
        assert!(macos_items_prefer_image([
            &["public.file-url"][..],
            &["public.tiff"][..],
        ]));
    }

    #[test]
    fn macos_finder_and_plain_file_items_keep_files() {
        // Finder 复制图片文件实测类型
        assert!(!macos_items_prefer_image([&[
            "public.file-url",
            "public.utf16-external-plain-text",
            "public.utf8-plain-text",
            "com.apple.icns",
        ][..]]));
        // 即使同时存在 TIFF 与 Finder 标记，也必须保留为文件传输
        assert!(!macos_items_prefer_image([&[
            "public.file-url",
            "public.tiff",
            "com.apple.icns",
        ][..]]));
        assert!(!macos_items_prefer_image([&[
            "public.file-url",
            "public.tiff",
            "com.apple.finder.node",
        ][..]]));
        assert!(!macos_items_prefer_image([
            &["public.file-url", "public.tiff"][..],
            &["com.apple.icns"][..],
        ]));
        assert!(!macos_items_prefer_image([&["public.file-url"][..]]));
        assert!(!macos_items_prefer_image(std::iter::empty::<&[&str]>()));
    }

    #[test]
    fn capture_payload_prefers_image_for_single_non_dir_file_with_image() {
        let expected_fingerprint = test_cached_image().image.fingerprint();
        let missing_chat_cache = env::temp_dir().join(format!(
            "zipover-chat-cache-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut stub = StubClipboard::new(vec![missing_chat_cache], true, || {
            Ok(Some(test_cached_image()))
        });
        let mut cache = CaptureCache::Empty;
        let mut read_files_calls = 0;

        let first = capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap();
        assert!(matches!(
            first,
            Some(CapturedPayload::Image(ref image)) if image.fingerprint() == expected_fingerprint
        ));
        assert_eq!(stub.prefer_image_calls, 1);
        assert_eq!(stub.image_calls, 1);
        assert_eq!(stub.saw_cached_image, Some(false));
        assert_eq!(read_files_calls, 0);
        assert!(matches!(cache, CaptureCache::Image(_)));

        let second = capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap();
        assert!(matches!(
            second,
            Some(CapturedPayload::Image(ref image)) if image.fingerprint() == expected_fingerprint
        ));
        assert_eq!(stub.prefer_image_calls, 2);
        assert_eq!(stub.image_calls, 2);
        assert_eq!(stub.saw_cached_image, Some(true));
        assert_eq!(read_files_calls, 0);
    }

    #[test]
    fn capture_payload_keeps_files_for_multi_file_directory_or_no_image() {
        // (a) 多文件不探测图片
        let mut stub = StubClipboard::new(
            vec![PathBuf::from("Cargo.toml"), PathBuf::from("Cargo.lock")],
            true,
            || Ok(Some(test_cached_image())),
        );
        let mut cache = CaptureCache::Empty;
        let mut read_files_calls = 0;
        let payload = capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap();
        assert!(matches!(payload, Some(CapturedPayload::Files(_))));
        assert_eq!(stub.prefer_image_calls, 0);
        assert_eq!(stub.image_calls, 0);
        assert_eq!(read_files_calls, 1);

        // (b) 单目录不探测图片
        let mut stub = StubClipboard::new(vec![env::temp_dir()], true, || {
            Ok(Some(test_cached_image()))
        });
        let mut cache = CaptureCache::Empty;
        let mut read_files_calls = 0;
        let payload = capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap();
        assert!(matches!(payload, Some(CapturedPayload::Files(_))));
        assert_eq!(stub.prefer_image_calls, 0);
        assert_eq!(stub.image_calls, 0);
        assert_eq!(read_files_calls, 1);

        // (c) 单文件且平台判定为不优先读图片（如 Finder）保持文件并命中缓存
        let mut stub = StubClipboard::new(vec![PathBuf::from("Cargo.toml")], false, || {
            Ok(Some(test_cached_image()))
        });
        let mut cache = CaptureCache::Empty;
        let mut read_files_calls = 0;
        assert!(matches!(
            capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap(),
            Some(CapturedPayload::Files(_))
        ));
        assert_eq!(stub.prefer_image_calls, 1);
        assert_eq!(stub.image_calls, 0);
        assert_eq!(read_files_calls, 1);
        assert!(matches!(
            capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap(),
            Some(CapturedPayload::Files(_))
        ));
        assert_eq!(stub.prefer_image_calls, 1);
        assert_eq!(stub.image_calls, 0);
        assert_eq!(read_files_calls, 1);

        // (d) 单文件允许探测但剪贴板无图片时回退文件并缓存，后续轮询不再重复探测图片
        let mut stub = StubClipboard::new(vec![PathBuf::from("Cargo.toml")], true, || Ok(None));
        let mut cache = CaptureCache::Empty;
        let mut read_files_calls = 0;
        assert!(matches!(
            capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap(),
            Some(CapturedPayload::Files(_))
        ));
        assert_eq!(stub.prefer_image_calls, 1);
        assert_eq!(stub.image_calls, 1);
        assert_eq!(read_files_calls, 1);
        assert!(matches!(cache, CaptureCache::Files { .. }));
        assert!(matches!(
            capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).unwrap(),
            Some(CapturedPayload::Files(_))
        ));
        assert_eq!(stub.prefer_image_calls, 1);
        assert_eq!(stub.image_calls, 1);
        assert_eq!(read_files_calls, 1);

        // (e) 单文件探测图片失败时清空缓存并返回错误
        let mut stub = StubClipboard::new(vec![PathBuf::from("Cargo.toml")], true, || {
            Err(anyhow!("decode failed"))
        });
        let mut cache = CaptureCache::Image(test_cached_image());
        let mut read_files_calls = 0;
        assert!(capture_with_stub(&mut stub, &mut cache, &mut read_files_calls).is_err());
        assert!(matches!(cache, CaptureCache::Empty));
        assert_eq!(read_files_calls, 0);
    }

    #[test]
    fn copy_rejects_empty_or_missing_paths_before_accessing_clipboard() {
        assert!(copy_paths(Vec::new()).is_err());
        let missing = env::temp_dir().join(format!(
            "zipover-missing-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(copy_paths(vec![missing]).is_err());
    }

    #[test]
    fn copy_resolves_relative_paths_before_writing() {
        let relative = PathBuf::from("Cargo.toml");
        assert_eq!(
            normalize_copy_paths(vec![relative.clone()]).unwrap(),
            vec![relative.canonicalize().unwrap()]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "供 Linux 剪贴板所有权测试启动的内部子进程"]
    fn linux_copy_owner_fixture() {
        if let Some(path) = env::var_os("ZIPOVER_TEST_COPY_PATH") {
            copy_paths(vec![path.into()]).unwrap();
        }
    }

    // 仅在未运行剪贴板管理器的隔离 X 服务器上执行：
    // env -u WAYLAND_DISPLAY ZIPOVER_TEST_CLIPBOARD_ISOLATED=1 xvfb-run -a \
    // cargo test -p zipover-core clipboard::tests::linux_copy_keeps_owner_until_clipboard_is_replaced -- --ignored --exact
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "需要隔离的 X11 剪贴板；执行命令见本测试上方注释"]
    fn linux_copy_keeps_owner_until_clipboard_is_replaced() {
        use std::process::{Child, Command, Stdio};

        assert_eq!(
            env::var("ZIPOVER_TEST_CLIPBOARD_ISOLATED").as_deref(),
            Ok("1")
        );
        assert!(env::var_os("DISPLAY").is_some());
        assert!(env::var_os("WAYLAND_DISPLAY").is_none());

        struct Owner(Child);
        impl Drop for Owner {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
            }
        }

        let path = env::temp_dir().join(format!("zipover-copy-owner-{}", std::process::id()));
        fs::write(&path, b"clipboard owner fixture").unwrap();
        let expected = vec![path.canonicalize().unwrap()];
        let mut owner = Owner(
            Command::new(env::current_exe().unwrap())
                .args([
                    "clipboard::tests::linux_copy_owner_fixture",
                    "--ignored",
                    "--exact",
                ])
                .env("ZIPOVER_TEST_COPY_PATH", &path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .spawn()
                .unwrap(),
        );
        let mut clipboard = Clipboard::new().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while clipboard.get().file_list().ok().as_ref() != Some(&expected) {
            assert!(
                owner.0.try_wait().unwrap().is_none(),
                "copy owner exited before writing"
            );
            assert!(
                Instant::now() < deadline,
                "copy owner never wrote the file list"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(owner.0.try_wait().unwrap().is_none());
        assert_eq!(clipboard.get().file_list().unwrap(), expected);
        assert_eq!(clipboard.get().file_list().unwrap(), expected);

        clipboard.set_text("replacement".to_owned()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = owner.0.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(
                Instant::now() < deadline,
                "copy owner did not exit after replacement"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(clipboard.get_text().unwrap(), "replacement");
        fs::remove_file(path).unwrap();
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "会改写系统剪贴板；仅在隔离的 Windows 会话中执行"]
    fn copying_files_replaces_stale_text_and_image_formats() {
        use arboard::ImageData;
        use std::borrow::Cow;

        let path = env::temp_dir().join(format!("zipover-copy-formats-{}", std::process::id()));
        fs::write(&path, b"clipboard format fixture").unwrap();
        let mut clipboard = Clipboard::new().unwrap();
        clipboard.set_text("stale text".to_owned()).unwrap();
        copy_paths(vec![path.clone()]).unwrap();
        assert!(clipboard.get_text().is_err());
        assert_eq!(
            normalize_copy_paths(clipboard.get().file_list().unwrap()).unwrap(),
            vec![path.canonicalize().unwrap()]
        );

        clipboard
            .set_image(ImageData {
                width: 1,
                height: 1,
                bytes: Cow::Owned(vec![255, 0, 0, 255]),
            })
            .unwrap();
        copy_paths(vec![path.clone()]).unwrap();
        assert!(clipboard.get_image().is_err());
        assert_eq!(
            normalize_copy_paths(clipboard.get().file_list().unwrap()).unwrap(),
            vec![path.canonicalize().unwrap()]
        );
        clipboard.clear().unwrap();
        fs::remove_file(path).unwrap();
    }
}
