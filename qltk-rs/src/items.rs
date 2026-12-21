//! Item template loader reading real `vj^n^ritem1.rs` (`NRS1` RMS cache) for `"Tìm ID"`.

use std::fs;
use std::path::Path;

use nro_modkit::fold_vi;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemCatalogEntry {
    pub id: i16,
    pub item_type: i8,
    pub gender: i8,
    pub name: String,
    pub desc: String,
    #[serde(skip)]
    pub folded: String,
}

pub fn load_item_catalog(base_dir: &Path) -> Vec<ItemCatalogEntry> {
    let candidates = [
        base_dir.join("data").join("shared").join("vj^n^ritem1.rs"),
        base_dir.join("game").join("shared").join("vj^n^ritem1.rs"),
        base_dir.join("..").join("auto-win-dt").join("data").join("shared").join("vj^n^ritem1.rs"),
    ];
    for p in &candidates {
        if let Ok(raw) = fs::read(p) {
            if let Some(items) = parse_nrs1_items(&raw) {
                return items;
            }
        }
    }
    fallback_core_items()
}

pub fn search_items(catalog: &[ItemCatalogEntry], query: &str, limit: usize) -> Vec<ItemCatalogEntry> {
    let q = query.trim();
    let cap = limit.clamp(1, 100);
    if q.is_empty() {
        return catalog.iter().take(cap).cloned().collect();
    }
    let q_id = q.parse::<i16>().ok();
    let q_fold = fold_vi(q);
    let mut out = Vec::new();
    for it in catalog {
        if Some(it.id) == q_id
            || (!q_fold.is_empty() && it.folded.contains(&q_fold))
            || it.id.to_string().contains(q)
        {
            out.push(it.clone());
            if out.len() >= cap {
                break;
            }
        }
    }
    out
}

fn parse_nrs1_items(buf: &[u8]) -> Option<Vec<ItemCatalogEntry>> {
    if buf.len() < 36 || &buf[..4] != b"NRS1" {
        return None;
    }
    let mut o = 32usize;
    let _vc = read_i8(buf, &mut o)?;
    let kind = read_i8(buf, &mut o)?;
    if kind != 1 {
        return None;
    }
    let count = read_u16(buf, &mut o)? as usize;
    let mut out = Vec::with_capacity(count.min(4096));
    for id in 0..count {
        let item_type = read_i8(buf, &mut o)?;
        let gender = read_i8(buf, &mut o)?;
        let name = read_utf(buf, &mut o)?;
        let desc = read_utf(buf, &mut o)?;
        let _level = read_i8(buf, &mut o)?;
        let _str_req = read_i32(buf, &mut o)?;
        let _icon = read_i16(buf, &mut o)?;
        let _part = read_i16(buf, &mut o)?;
        let _stack = read_u8(buf, &mut o)?;
        if !name.is_empty() {
            let folded = fold_vi(&format!("{} {}", name, desc));
            out.push(ItemCatalogEntry {
                id: id as i16,
                item_type,
                gender,
                name,
                desc,
                folded,
            });
        }
    }
    Some(out)
}

fn read_u8(buf: &[u8], o: &mut usize) -> Option<u8> {
    let v = *buf.get(*o)?;
    *o += 1;
    Some(v)
}
fn read_i8(buf: &[u8], o: &mut usize) -> Option<i8> {
    Some(read_u8(buf, o)? as i8)
}
fn read_u16(buf: &[u8], o: &mut usize) -> Option<u16> {
    let s = buf.get(*o..*o + 2)?;
    *o += 2;
    Some(u16::from_be_bytes([s[0], s[1]]))
}
fn read_i16(buf: &[u8], o: &mut usize) -> Option<i16> {
    Some(read_u16(buf, o)? as i16)
}
fn read_i32(buf: &[u8], o: &mut usize) -> Option<i32> {
    let s = buf.get(*o..*o + 4)?;
    *o += 4;
    Some(i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}
fn read_utf(buf: &[u8], o: &mut usize) -> Option<String> {
    let len = read_u16(buf, o)? as usize;
    let s = buf.get(*o..*o + len)?;
    *o += len;
    Some(String::from_utf8_lossy(s).into_owned())
}

fn fallback_core_items() -> Vec<ItemCatalogEntry> {
    let rows: &[(i16, i8, &str, &str)] = &[
        (220, 14, "Đá lục bảo", "Gặp bà Hạt Mít để sử dụng"),
        (221, 14, "Đá Saphia", "Gặp bà Hạt Mít để sử dụng"),
        (222, 14, "Đá Ruby", "Gặp bà Hạt Mít để sử dụng"),
        (223, 14, "Đá Titan", "Gặp bà Hạt Mít để sử dụng"),
        (224, 14, "Đá thạch anh tím", "Gặp bà Hạt Mít để sử dụng"),
        (225, 15, "Mảnh đá vụn", "Gặp bà Hạt Mít để sử dụng"),
        (226, 16, "Bình nước phép", "Gặp bà Hạt Mít để sử dụng"),
        (591, 5, "Cải trang Siêu Thần", "Cải trang Siêu Thần"),
        (883, 5, "Cải trang Black Gohan Rose", "Vật phẩm sự kiện"),
        (905, 5, "Cải trang Siêu Thần Trái Đất", "Vật phẩm sự kiện"),
        (907, 5, "Cải trang Siêu thần Namếc", "Vật phẩm sự kiện"),
        (911, 5, "Cải trang Siêu Thần Xayda", "Vật phẩm sự kiện"),
        (925, 12, "Ngọc rồng băng 1 sao", "Thu thập để ước Rồng Băng"),
        (1760, 11, "Đeo lưng Kẹo Noel", "Vật phẩm sự kiện"),
        (1958, 27, "Túi ngọc rồng băng", "Vật phẩm sự kiện"),
    ];
    rows.iter()
        .map(|&(id, item_type, name, desc)| ItemCatalogEntry {
            id,
            item_type,
            gender: 3,
            name: name.to_string(),
            desc: desc.to_string(),
            folded: fold_vi(&format!("{} {}", name, desc)),
        })
        .collect()
}
