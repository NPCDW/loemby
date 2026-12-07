use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

pub fn read_file(path: &Path) -> anyhow::Result<String> {
    Ok(fs::read_to_string(path)?)
}

pub fn create_file_if_not_exist<P: AsRef<Path>>(path: &P) -> io::Result<()> {
    let path = path.as_ref();
    let parent = path.parent().unwrap();
    if !parent.exists() {
        fs::create_dir_all(&parent)?;
    }
    if !path.exists() {
        File::create(path)?;
    }
    Ok(())
}

pub fn mkdir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    fs::create_dir_all(path)
}

pub fn write_file<P: AsRef<Path>>(path: P, text: &str) {
    let mut file = File::create(path).unwrap_or_else(|e| {
        panic!("Could not create file: {:?}", e);
    });
    file.write_all(text.as_bytes()).unwrap_or_else(|e| {
        panic!("Write file: {:?}", e);
    });
}

pub fn copy<P: AsRef<Path>>(src: &P, dst: &P) -> anyhow::Result<()> {
    fs::copy(src, dst)?;
    Ok(())
}

pub fn rename<P: AsRef<Path>>(src: P, dst: P) -> anyhow::Result<()> {
    fs::rename(src, dst)?;
    Ok(())
}
