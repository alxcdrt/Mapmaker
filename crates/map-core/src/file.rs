//! Saving maps to files.

use crate::document::{Document, Kind, Object, SMALLEST_BORDER, Shape};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;

pub const EXTENSION: &str = "mapmaker";
/// 1: land, lakes, rivers, forests and labels. 2: places.
/// 3: roads, mountains and hills. 4: countries.
/// 5: borders, compass roses and titles.
const VERSION: u32 = 5;
/// Map positions beyond this are surely a mistake.
const FARTHEST: f32 = 1e6;

#[derive(Serialize, Deserialize)]
struct Contents {
    version: u32,
    next_id: u64,
    objects: Vec<Object>,
}

#[derive(Deserialize)]
struct Header {
    version: u32,
}

#[derive(Debug)]
pub enum LoadError {
    Unreadable(io::Error),
    NotAMap,
    Newer,
    Damaged(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Unreadable(error) => write!(f, "{error}"),
            Self::NotAMap => write!(f, "this is not a Mapmaker map, or it is damaged"),
            Self::Newer => write!(f, "this map needs a newer version of Mapmaker"),
            Self::Damaged(problem) => write!(f, "the map is damaged: {problem}"),
        }
    }
}

fn encode(map: &Document) -> serde_json::Result<String> {
    encode_objects(map, map.objects().iter())
}

/// The text of a map file with some of a map's objects.
pub(crate) fn encode_objects<'a>(
    map: &Document,
    objects: impl Iterator<Item = &'a Arc<Object>>,
) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&Contents {
        version: VERSION,
        next_id: map.next_id(),
        objects: objects.map(|o| o.as_ref().clone()).collect(),
    })
}

pub(crate) fn decode(text: &str) -> Result<Document, LoadError> {
    let header: Header = serde_json::from_str(text).map_err(|_| LoadError::NotAMap)?;
    if header.version > VERSION {
        return Err(LoadError::Newer);
    }
    let damaged = |problem: &str| Err(LoadError::Damaged(problem.to_owned()));
    if header.version == 0 {
        return damaged("unknown version");
    }
    let contents: Contents =
        serde_json::from_str(text).map_err(|e| LoadError::Damaged(e.to_string()))?;
    let mut ids = HashSet::new();
    let mut has_border = false;
    for object in &contents.objects {
        if !ids.insert(object.id) {
            return damaged("two objects have the same ID");
        }
        if object.id.0 >= contents.next_id {
            return damaged("an object's ID is out of range");
        }
        if object.points.len() < object.kind().minimum_points() {
            return damaged("an object has too few points");
        }
        if object.kind().is_point() && object.points.len() != 1 {
            return damaged("an object has too many points");
        }
        if object.kind() == Kind::Border {
            // Positions are rounded, so the sides may be a little too short.
            let smallest = SMALLEST_BORDER - 1.0;
            let large = |[min, max]: [[f32; 2]; 2]| (0..2).all(|k| max[k] - min[k] >= smallest);
            if !object.border_box().is_some_and(large) {
                return damaged("the border is not a large enough rectangle");
            }
            if std::mem::replace(&mut has_border, true) {
                return damaged("there are two borders");
            }
        }
        let sensible = |v: &f32| v.is_finite() && v.abs() <= FARTHEST;
        let mut numbers = object.points.iter().flatten().chain(&object.anchor);
        let lettering = match object.shape {
            Shape::Label { size, tracking, .. } => [size, tracking, 0.0],
            Shape::Place {
                name_offset: [x, y],
                ..
            } => [x, y, 0.0],
            Shape::Country {
                name_offset: [x, y],
                size,
                ..
            } => [x, y, size],
            Shape::Compass { size } | Shape::Title { size, .. } => [size, 0.0, 0.0],
            _ => [0.0; 3],
        };
        if !numbers.all(sensible) || !sensible(&object.roughness) || !lettering.iter().all(sensible)
        {
            return damaged("a number is out of range");
        }
    }
    Ok(Document::from_parts(contents.objects, contents.next_id))
}

pub fn load(path: &Path) -> Result<Document, LoadError> {
    let bytes = std::fs::read(path).map_err(LoadError::Unreadable)?;
    decode(std::str::from_utf8(&bytes).map_err(|_| LoadError::NotAMap)?)
}

/// Saves a map. If this fails, any file already there is left as it was.
pub fn save(map: &Document, path: &Path) -> io::Result<()> {
    let text = encode(map)?;
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = path.with_file_name(name);
    let result = write_file(&temporary, &text).and_then(|()| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn write_file(path: &Path, text: &str) -> io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A new folder that is removed afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("mapmaker-test-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn maps_survive_saving_and_loading() {
        let folder = Folder::new("round-trip");
        let path = folder.0.join("world.mapmaker");
        let mut map = Document::demo();
        let mut object = map.objects()[0].as_ref().clone();
        object.notes = "Founded in 1021.\n\"Old\" capital: Ærenfell".to_owned();
        object.points[0] = [0.1, 1.0 / 3.0];
        map.replace(object);
        // A deleted object's ID must stay used.
        let last = map.objects().last().unwrap().id;
        map.remove(last);
        map.commit();

        save(&map, &path).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.objects(), map.objects());
        assert_eq!(loaded.next_id(), map.next_id());
        assert!(!loaded.is_unsaved() && !loaded.can_undo());

        // Saving again replaces the file and leaves nothing else behind.
        save(&Document::default(), &path).unwrap();
        assert!(load(&path).unwrap().objects().is_empty());
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let folder = Folder::new("failed-save");
        let path = folder.0.join("world.mapmaker");
        save(&Document::demo(), &path).unwrap();
        let before = std::fs::read(&path).unwrap();

        // Windows refuses to replace a read-only file.
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions.clone()).unwrap();
        let result = save(&Document::default(), &path);
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();
        if result.is_err() {
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }

        // A folder in the way always fails.
        let blocked = folder.0.join("blocked");
        std::fs::create_dir_all(blocked.join("inside")).unwrap();
        assert!(save(&Document::demo(), &blocked).is_err());
        assert!(blocked.join("inside").is_dir());
        assert!(save(&Document::demo(), &folder.0.join("missing/world.mapmaker")).is_err());
        assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2);
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(matches!(decode("hello"), Err(LoadError::NotAMap)));
        assert!(matches!(decode("{}"), Err(LoadError::NotAMap)));
        let newer = r#"{"version": 6, "something": "new"}"#;
        assert!(matches!(decode(newer), Err(LoadError::Newer)));

        let good = encode(&Document::demo()).unwrap();
        assert!(decode(&good).is_ok());
        assert!(decode(&good[..good.len() / 2]).is_err());
        let replaced = |from: &str, to: &str| {
            assert!(good.contains(from), "{from}");
            decode(&good.replacen(from, to, 1))
        };
        let is_damaged = |result| matches!(result, Err(LoadError::Damaged(_)));
        assert!(is_damaged(replaced("\"id\": 2", "\"id\": 1")));
        assert!(is_damaged(replaced("\"next_id\": 28", "\"next_id\": 27")));
        assert!(is_damaged(replaced(
            "\"kind\": \"lake\"",
            "\"kind\": \"volcano\""
        )));
        assert!(is_damaged(replaced("420.0", "4e30")));
        assert!(is_damaged(replaced("420.0", "null")));

        assert!(is_damaged(replaced(
            "\"style\": \"temple\"",
            "\"style\": \"pub\""
        )));
        assert!(is_damaged(replaced(
            "\"style\": \"trail\"",
            "\"style\": \"rail\""
        )));

        let mut country = Document::default();
        country.add_country(&[[0.0, 0.0], [9.0, 0.0], [0.0, 9.0]], 1.0);
        let country = encode(&country).unwrap();
        assert!(decode(&country).is_ok());
        for (from, to) in [
            ("\"red\"", "\"plaid\""),
            ("\"size\": 16.0", "\"size\": 1e30"),
            ("\"name_offset\"", "\"offset\""),
        ] {
            assert!(country.contains(from), "{from}");
            assert!(is_damaged(decode(&country.replacen(from, to, 1))));
        }

        let border = |points: &[[f32; 2]], count| {
            let mut map = Document::default();
            for _ in 0..count {
                let style = crate::document::BorderStyle::Lines;
                map.add(Shape::Border { style }, points, 1.0);
            }
            decode(&encode(&map).unwrap())
        };
        assert!(border(&[[0.0, 0.0], [200.0, -200.0]], 1).is_ok());
        assert!(is_damaged(border(&[[0.0, 0.0], [200.0, 200.0]], 2)));
        assert!(is_damaged(border(&[[0.0, 0.0], [200.0, 50.0]], 1)));
        assert!(is_damaged(border(&[[0.0; 2], [200.0; 2], [300.0; 2]], 1)));
        assert!(is_damaged(replaced("\"scale\"", "\"fish\"")));
        assert!(is_damaged(replaced("\"size\": 250.0", "\"size\": 1e30")));

        // A place with two points.
        let demo = Document::demo();
        let place = demo.objects().iter().find(|o| o.kind() == Kind::Place);
        let mut place = place.unwrap().as_ref().clone();
        place.points.push([5.0, 5.0]);
        let place = Document::from_parts(vec![place], 100);
        assert!(is_damaged(decode(&encode(&place).unwrap())));

        let mut few = Document::default();
        few.add(Shape::Land, &[[0.0, 0.0], [1.0, 1.0]], 1.0);
        assert!(is_damaged(decode(&encode(&few).unwrap())));
    }

    #[test]
    fn maps_from_version_1_open() {
        let text = include_str!("../tests/data/version-1.mapmaker");
        assert!(text.contains("\"version\": 1"));
        let map = decode(text).unwrap();
        let ids: Vec<u64> = map.objects().iter().map(|o| o.id.0).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(map.next_id(), 10);
        assert_eq!(map.objects()[0].notes, "Île d'Eldermere\nFounded in 1021");
        // The same as today's demo map, apart from the notes.
        let demo = Document::demo();
        for (old, new) in map.objects().iter().zip(demo.objects()) {
            assert!(old.looks_like(new), "{:?}", old.id);
        }
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
    }

    #[test]
    fn maps_from_version_2_open() {
        let text = include_str!("../tests/data/version-2.mapmaker");
        assert!(text.contains("\"version\": 2"));
        let map = decode(text).unwrap();
        let ids: Vec<u64> = map.objects().iter().map(|o| o.id.0).collect();
        assert_eq!(ids, (1..=15).collect::<Vec<_>>());
        assert_eq!(map.next_id(), 17);
        assert_eq!(
            map.objects()[9].notes,
            "Port of Île d'Eldermere\nTwo harbors"
        );
        let demo = Document::demo();
        for (old, new) in map.objects().iter().zip(demo.objects()) {
            assert!(old.looks_like(new), "{:?}", old.id);
        }
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
    }

    #[test]
    fn maps_from_version_3_open() {
        let text = include_str!("../tests/data/version-3.mapmaker");
        assert!(text.contains("\"version\": 3"));
        let map = decode(text).unwrap();
        let ids: Vec<u64> = map.objects().iter().map(|o| o.id.0).collect();
        assert_eq!(ids, (1..=20).collect::<Vec<_>>());
        assert_eq!(map.next_id(), 22);
        assert_eq!(map.objects()[18].notes, "The Queen's Road\nPaved");
        let demo = Document::demo();
        for (old, new) in map.objects().iter().zip(demo.objects()) {
            assert!(old.looks_like(new), "{:?}", old.id);
        }
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
    }

    #[test]
    fn maps_from_version_4_open() {
        let text = include_str!("../tests/data/version-4.mapmaker");
        assert!(text.contains("\"version\": 4"));
        let map = decode(text).unwrap();
        let ids: Vec<u64> = map.objects().iter().map(|o| o.id.0).collect();
        assert_eq!(ids, (1..=23).collect::<Vec<_>>());
        assert_eq!(map.next_id(), 25);
        assert_eq!(
            map.objects()[22].notes,
            "The Duchy of Ostmere\nFounded in 1204"
        );
        let demo = Document::demo();
        for (old, new) in map.objects().iter().zip(demo.objects()) {
            assert!(old.looks_like(new), "{:?}", old.id);
        }
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
    }

    #[test]
    fn countries_keep_their_order() {
        let mut map = Document::default();
        let points = [[0.0, 0.0], [90.0, 0.0], [0.0, 90.0]];
        let first = map.add_country(&points, 1.0);
        map.add_country(&points, 1.0);
        map.bring_to_front(first);
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
        assert_eq!(again.objects()[1].id, first);
    }

    #[test]
    fn missing_files_are_reported() {
        assert!(matches!(
            load(Path::new("no such file")),
            Err(LoadError::Unreadable(_))
        ));
    }

    #[test]
    fn locks_are_saved() {
        let mut map = Document::demo();
        assert!(!encode(&map).unwrap().contains("locked"));
        let mut object = map.objects()[3].as_ref().clone();
        object.locked = true;
        map.replace(object);
        let again = decode(&encode(&map).unwrap()).unwrap();
        assert_eq!(again.objects(), map.objects());
        assert!(again.objects()[3].locked);

        for old in [
            include_str!("../tests/data/version-1.mapmaker"),
            include_str!("../tests/data/version-2.mapmaker"),
            include_str!("../tests/data/version-3.mapmaker"),
            include_str!("../tests/data/version-4.mapmaker"),
        ] {
            assert!(decode(old).unwrap().objects().iter().all(|o| !o.locked));
        }
    }
}
