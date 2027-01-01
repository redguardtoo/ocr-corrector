use std::fmt;
use std::io::Read;

use flate2::read::DeflateDecoder;

const EOCD_SIGNATURE: u32 = 0x0605_4b50;
const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const MAX_COMMENT: usize = 65_535;

#[derive(Debug)]
pub enum ZipError {
    Invalid(String),
    Io(std::io::Error),
}

impl fmt::Display for ZipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(message) => write!(f, "invalid zip archive: {message}"),
            Self::Io(error) => write!(f, "zip read failed: {error}"),
        }
    }
}

impl std::error::Error for ZipError {}

impl From<std::io::Error> for ZipError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

pub struct Entry {
    pub name: String,
    pub method: u16,
    pub compressed_size: usize,
    pub local_offset: usize,
}

pub struct Archive<'a> {
    bytes: &'a [u8],
    pub entries: Vec<Entry>,
}

fn u16_at(bytes: &[u8], offset: usize) -> Result<u16, ZipError> {
    bytes
        .get(offset..offset + 2)
        .map(|slice| u16::from_le_bytes([slice[0], slice[1]]))
        .ok_or_else(|| ZipError::Invalid(format!("truncated u16 at {offset}")))
}

fn u32_at(bytes: &[u8], offset: usize) -> Result<u32, ZipError> {
    bytes
        .get(offset..offset + 4)
        .map(|slice| u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
        .ok_or_else(|| ZipError::Invalid(format!("truncated u32 at {offset}")))
}

fn find_eocd(bytes: &[u8]) -> Result<usize, ZipError> {
    let start = bytes.len().saturating_sub(MAX_COMMENT + 22);
    let mut found = None;
    for offset in start..bytes.len().saturating_sub(3) {
        if u32_at(bytes, offset).ok() == Some(EOCD_SIGNATURE) {
            found = Some(offset);
        }
    }
    found.ok_or_else(|| ZipError::Invalid("end of central directory not found".to_owned()))
}

pub fn open(bytes: &[u8]) -> Result<Archive<'_>, ZipError> {
    let eocd = find_eocd(bytes)?;
    let total = u16_at(bytes, eocd + 10)? as usize;
    let directory_offset = u32_at(bytes, eocd + 16)? as usize;
    let directory_size = u32_at(bytes, eocd + 12)? as usize;

    if total == u16::MAX as usize || directory_offset == u32::MAX as usize {
        return Err(ZipError::Invalid(
            "zip64 archives are not supported".to_owned(),
        ));
    }
    if directory_offset + directory_size > bytes.len() {
        return Err(ZipError::Invalid(
            "central directory out of bounds".to_owned(),
        ));
    }

    let mut entries = Vec::with_capacity(total);
    let mut cursor = directory_offset;
    for _ in 0..total {
        if u32_at(bytes, cursor)? != CENTRAL_SIGNATURE {
            return Err(ZipError::Invalid(format!(
                "bad central directory signature at {cursor}"
            )));
        }
        let method = u16_at(bytes, cursor + 10)?;
        let compressed_size = u32_at(bytes, cursor + 20)? as usize;
        let name_length = u16_at(bytes, cursor + 28)? as usize;
        let extra_length = u16_at(bytes, cursor + 30)? as usize;
        let comment_length = u16_at(bytes, cursor + 32)? as usize;
        let local_offset = u32_at(bytes, cursor + 42)? as usize;

        if compressed_size == u32::MAX as usize || local_offset == u32::MAX as usize {
            return Err(ZipError::Invalid("zip64 entry is not supported".to_owned()));
        }

        let name_start = cursor + 46;
        let name_bytes = bytes
            .get(name_start..name_start + name_length)
            .ok_or_else(|| ZipError::Invalid("truncated entry name".to_owned()))?;
        let name = String::from_utf8_lossy(name_bytes).into_owned();

        entries.push(Entry {
            name,
            method,
            compressed_size,
            local_offset,
        });

        cursor = name_start + name_length + extra_length + comment_length;
    }

    Ok(Archive { bytes, entries })
}

impl Archive<'_> {
    pub fn has(&self, name: &str) -> bool {
        self.entries.iter().any(|entry| entry.name == name)
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, ZipError> {
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.name == name)
            .ok_or_else(|| ZipError::Invalid(format!("entry not found: {name}")))?;

        if u32_at(self.bytes, entry.local_offset)? != LOCAL_SIGNATURE {
            return Err(ZipError::Invalid(format!(
                "bad local header signature for {name}"
            )));
        }
        let name_length = u16_at(self.bytes, entry.local_offset + 26)? as usize;
        let extra_length = u16_at(self.bytes, entry.local_offset + 28)? as usize;
        let data_start = entry.local_offset + 30 + name_length + extra_length;
        let data = self
            .bytes
            .get(data_start..data_start + entry.compressed_size)
            .ok_or_else(|| ZipError::Invalid(format!("truncated data for {name}")))?;

        match entry.method {
            0 => Ok(data.to_vec()),
            8 => {
                let mut output = Vec::new();
                DeflateDecoder::new(data).read_to_end(&mut output)?;
                Ok(output)
            }
            other => Err(ZipError::Invalid(format!(
                "unsupported compression method {other} for {name}"
            ))),
        }
    }
}
