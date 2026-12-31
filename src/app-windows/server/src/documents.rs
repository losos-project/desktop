//! The kinds of files an app says it opens, as the endings of their names.

use std::path::Path;

use plist::{Dictionary, Value};

/// What an app's Info.plist says of documents.
pub struct Documents(Dictionary);

impl Documents {
    /// The endings, such as `.docx`, that the app at `path` opens.
    pub fn of(path: &Path) -> Vec<String> {
        Value::from_file(path.join("Contents/Info.plist"))
            .ok()
            .and_then(Value::into_dictionary)
            .map_or_else(Vec::new, |info| Self(info).endings())
    }

    fn endings(&self) -> Vec<String> {
        let mut found = Vec::new();
        for kind in Self::folders(&self.0, "CFBundleDocumentTypes") {
            found.extend(Self::texts(kind, "CFBundleTypeExtensions"));
            for name in Self::texts(kind, "LSItemContentTypes") {
                found.extend(self.declared(&name));
                found.extend(Self::known(&name).iter().map(ToString::to_string));
            }
        }
        // An app that takes any file, as archivers do, opens none for good.
        found.retain(|ending| ending != "*" && !ending.is_empty());
        let mut endings: Vec<String> = found
            .into_iter()
            .map(|ending| format!(".{}", ending.to_lowercase()))
            .collect();
        endings.sort();
        endings.dedup();
        endings
    }

    /// The endings of a type that the app itself declares.
    fn declared(&self, name: &str) -> Vec<String> {
        ["UTExportedTypeDeclarations", "UTImportedTypeDeclarations"]
            .into_iter()
            .flat_map(|key| Self::folders(&self.0, key))
            .filter(|one| one.get("UTTypeIdentifier").and_then(Value::as_string) == Some(name))
            .filter_map(|one| one.get("UTTypeTagSpecification")?.as_dictionary())
            .flat_map(|tags| Self::texts(tags, "public.filename-extension"))
            .collect()
    }

    fn folders<'a>(
        from: &'a Dictionary,
        key: &str,
    ) -> impl Iterator<Item = &'a Dictionary> + use<'a> {
        let all = from.get(key).and_then(Value::as_array);
        all.into_iter().flatten().filter_map(Value::as_dictionary)
    }

    /// A text, or several, under one key.
    fn texts(from: &Dictionary, key: &str) -> Vec<String> {
        match from.get(key) {
            Some(Value::String(one)) => vec![one.clone()],
            Some(Value::Array(all)) => {
                let texts = all.iter().filter_map(Value::as_string);
                texts.map(str::to_owned).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The types macOS itself declares that people's documents have.
    fn known(name: &str) -> &'static [&'static str] {
        match name {
            "public.plain-text" | "public.text" | "public.utf8-plain-text" => &["txt"],
            "net.daringfireball.markdown" => &["md", "markdown"],
            "public.rtf" => &["rtf"],
            "public.html" => &["html", "htm"],
            "public.xml" => &["xml"],
            "public.json" => &["json"],
            "public.comma-separated-values-text" => &["csv"],
            "com.adobe.pdf" => &["pdf"],
            "com.adobe.postscript" => &["ps"],
            "org.idpf.epub-container" => &["epub"],
            "com.microsoft.word.doc" => &["doc"],
            "org.openxmlformats.wordprocessingml.document" => &["docx"],
            "com.microsoft.excel.xls" => &["xls"],
            "org.openxmlformats.spreadsheetml.sheet" => &["xlsx"],
            "com.microsoft.powerpoint.ppt" => &["ppt"],
            "org.openxmlformats.presentationml.presentation" => &["pptx"],
            "org.oasis-open.opendocument.text" => &["odt"],
            "com.apple.iwork.pages.sffpages" => &["pages"],
            "com.apple.iwork.numbers.sffnumbers" => &["numbers"],
            "com.apple.iwork.keynote.sffkey" => &["key"],
            "public.image" => &["png", "jpg", "jpeg", "gif", "tiff", "heic", "bmp"],
            "public.png" => &["png"],
            "public.jpeg" => &["jpg", "jpeg"],
            "public.tiff" => &["tiff", "tif"],
            "public.heic" => &["heic"],
            "com.compuserve.gif" => &["gif"],
            "public.movie" | "public.audiovisual-content" => &["mov", "mp4", "m4v"],
            "com.apple.quicktime-movie" => &["mov"],
            "public.mpeg-4" => &["mp4"],
            "public.audio" => &["mp3", "m4a", "wav", "aiff"],
            "public.mp3" => &["mp3"],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests;
