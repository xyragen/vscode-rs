// Copyright (C) 2026 Xyragen
// Proprietary Software
// All Rights Reserved.
//
// Use of this software is permitted only as authorized
// under an applicable license agreement.
//
// Unauthorized copying, modification, or redistribution
// of the source code is prohibited.

//! Port of src/vs/base/common/zip.ts.

use std::collections::HashSet;

use crate::common::buffer::VSBuffer;

/// One uncompressed ZIP entry.
#[derive(Clone)]
pub struct ZipEntry {
    pub path: String,
    pub contents: VSBuffer,
}

/// Creates an uncompressed ZIP archive for in-memory files. ZIP64 is not supported.
pub fn create_zip(files: &[ZipEntry]) -> VSBuffer {
    if files.len() >= 0xffff {
        panic!("Too many files for a ZIP archive without ZIP64 support.");
    }

    let mut paths = HashSet::new();
    let mut total_length = 22usize;
    let mut entries: Vec<(VSBuffer, VSBuffer)> = Vec::with_capacity(files.len());

    for file in files {
        if file.path.contains('\\')
            || file.path.contains(':')
            || file.path.contains('\0')
            || file
                .path
                .split('/')
                .any(|segment| segment.is_empty() || segment == "." || segment == "..")
        {
            panic!("ZIP entries must have relative file paths.");
        }
        if !paths.insert(file.path.clone()) {
            panic!("ZIP entries must have unique paths.");
        }
        let name = VSBuffer::from_string(&file.path);
        if name.byte_length() > 0xffff {
            panic!("ZIP entry path is too long.");
        }
        total_length += 30 + 46 + 2 * name.byte_length() + file.contents.byte_length();
        if total_length >= 0xffffffff {
            panic!("ZIP archive is too large without ZIP64 support.");
        }
        entries.push((name, file.contents.clone()));
    }

    let local_files: Vec<VSBuffer> = Vec::new();
    let mut local_files = local_files;
    let mut central_directory: Vec<VSBuffer> = Vec::new();
    let mut offset = 0usize;
    let mut central_directory_length = 0usize;

    for (name, contents) in &entries {
        let mut header = VSBuffer::alloc(30);
        header.write_u32_le(0x04034b50, 0);
        header.write_u16_le(20, 4);
        header.write_u16_le(0x0800, 6);
        header.write_u16_le(0, 10);
        header.write_u16_le(0, 12);
        header.write_u32_le(crc32(contents), 14);
        header.write_u32_le(contents.byte_length() as u32, 18);
        header.write_u32_le(contents.byte_length() as u32, 22);
        header.write_u16_le(name.byte_length() as u16, 26);

        local_files.push(header.clone());
        local_files.push(name.clone());
        local_files.push(contents.clone());

        let mut central_header = VSBuffer::alloc(46);
        central_header.write_u32_le(0x02014b50, 0);
        central_header.write_u16_le(20, 4);
        central_header.set(&header.slice(4, Some(28)), 6);
        central_header.write_u32_le(offset as u32, 42);
        central_directory.push(central_header.clone());
        central_directory.push(name.clone());
        central_directory_length += central_header.byte_length() + name.byte_length();

        offset += header.byte_length() + name.byte_length() + contents.byte_length();
    }

    let mut end = VSBuffer::alloc(22);
    end.write_u32_le(0x06054b50, 0);
    end.write_u16_le(files.len() as u16, 8);
    end.write_u16_le(files.len() as u16, 10);
    end.write_u32_le(central_directory_length as u32, 12);
    end.write_u32_le(offset as u32, 16);

    let mut all = local_files;
    all.extend(central_directory);
    all.push(end);
    VSBuffer::concat(&all, Some(total_length))
}

fn crc32(contents: &VSBuffer) -> u32 {
    let mut table = [0u32; 256];
    for index in 0..256u32 {
        let mut value = index;
        for _ in 0..8 {
            value = if value & 1 == 1 {
                0xedb88320 ^ (value >> 1)
            } else {
                value >> 1
            };
        }
        table[index as usize] = value;
    }

    let mut crc = 0xffffffffu32;
    for byte in contents.buffer() {
        crc = table[((crc ^ *byte as u32) & 0xff) as usize] ^ (crc >> 8);
    }
    crc ^ 0xffffffff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_empty_archive() {
        let archive = create_zip(&[]);
        assert_eq!(
            archive.to_vec(),
            vec![
                0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn writes_stored_entries() {
        let name = "images/é.png";
        let name_length = VSBuffer::from_string(name).byte_length();
        let contents = VSBuffer::from_string("_123456789_").slice(1, Some(10));
        let archive = create_zip(&[
            ZipEntry {
                path: name.to_string(),
                contents: contents.clone(),
            },
            ZipEntry {
                path: "empty.png".to_string(),
                contents: VSBuffer::alloc(0),
            },
        ]);
        let second_offset = 30 + name_length + contents.byte_length();
        let central_offset = second_offset + 30 + "empty.png".len();
        let second_central_offset = central_offset + 46 + name_length;
        let end = archive.slice(archive.byte_length() - 22, None);

        assert_eq!(archive.read_u32_le(0), 0x04034b50);
        assert_eq!(archive.read_u16_le(6), 0x0800);
        assert_eq!(archive.read_u16_le(8), 0);
        assert_eq!(archive.read_u32_le(14), 0xcbf43926);
        assert_eq!(archive.read_u32_le(18), 9);
        assert_eq!(archive.read_u32_le(22), 9);
        assert_eq!(
            archive.slice(30, Some(30 + name_length)).to_string(),
            name
        );
        assert_eq!(
            archive.slice(30 + name_length, Some(second_offset)).to_string(),
            "123456789"
        );
        assert_eq!(archive.read_u32_le(second_offset), 0x04034b50);
        assert_eq!(archive.read_u32_le(second_offset + 14), 0);
        assert_eq!(archive.read_u32_le(central_offset), 0x02014b50);
        assert_eq!(
            archive.slice(central_offset + 6, Some(central_offset + 30)).to_vec(),
            archive.slice(4, Some(28)).to_vec()
        );
        assert_eq!(archive.read_u32_le(central_offset + 42), 0);
        assert_eq!(archive.read_u32_le(second_central_offset + 42), second_offset as u32);
        assert_eq!(end.read_u32_le(0), 0x06054b50);
        assert_eq!(end.read_u16_le(8), 2);
        assert_eq!(end.read_u16_le(10), 2);
        assert_eq!(end.read_u32_le(12), (2 * 46 + name_length + "empty.png".len()) as u32);
        assert_eq!(end.read_u32_le(16), central_offset as u32);
    }

    #[test]
    #[should_panic(expected = "relative file paths")]
    fn rejects_unsafe_paths() {
        for path in [
            "",
            "/absolute.png",
            "../outside.png",
            "images/../outside.png",
            "./image.png",
            "C:/image.png",
            "images\\image.png",
            "images//image.png",
            "image\0.png",
        ] {
            let _ = create_zip(&[ZipEntry {
                path: path.to_string(),
                contents: VSBuffer::alloc(0),
            }]);
        }
    }

    #[test]
    #[should_panic(expected = "unique paths")]
    fn rejects_duplicate_paths() {
        let file = ZipEntry {
            path: "image.png".to_string(),
            contents: VSBuffer::alloc(0),
        };
        let _ = create_zip(&[file.clone(), file]);
    }

    #[test]
    #[should_panic(expected = "path is too long")]
    fn checks_encoded_filename_length() {
        let _ = create_zip(&[ZipEntry {
            path: "é".repeat(0x8000),
            contents: VSBuffer::alloc(0),
        }]);
    }

    #[test]
    #[should_panic(expected = "Too many files")]
    fn rejects_entry_counts_requiring_zip64() {
        let files: Vec<ZipEntry> = (0..0xffff)
            .map(|_| ZipEntry {
                path: "image.png".to_string(),
                contents: VSBuffer::alloc(0),
            })
            .collect();
        let _ = create_zip(&files);
    }
}