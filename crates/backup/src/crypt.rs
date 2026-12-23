//! Files encrypted with a password in the `age` format, which common tools open.

use std::fs::File;
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::Path;

use age::secrecy::SecretString;
use age::{DecryptError, Decryptor, Encryptor, Identity, scrypt};

use crate::BackupError;

/// The scrypt cost as a power of two: about a second and 128 MB of memory on a phone.
const WORK_FACTOR: u8 = 17;

/// What the `age` tool uses, for a file encrypted again on a computer. More could take all memory.
const MAX_WORK_FACTOR: u8 = 18;

const CHUNK: usize = 64 * 1024;

pub fn encrypt(from: &Path, to: &Path, password: &str) -> Result<(), BackupError> {
    let mut recipient = scrypt::Recipient::new(SecretString::from(password));
    recipient.set_work_factor(WORK_FACTOR);
    let encryptor =
        Encryptor::with_recipients(std::iter::once(&recipient as _)).map_err(io::Error::other)?;
    let mut output = encryptor.wrap_output(BufWriter::new(File::create(to)?))?;
    io::copy(&mut File::open(from)?, &mut output)?;
    output.finish()?.flush()?;
    Ok(())
}

pub fn decrypt(from: &Path, to: &Path, password: &str) -> Result<(), BackupError> {
    let decryptor = Decryptor::new_buffered(BufReader::new(File::open(from)?))?;
    if !decryptor.is_scrypt() {
        return Err(BackupError::Foreign);
    }
    let mut identity = scrypt::Identity::new(SecretString::from(password));
    identity.set_max_work_factor(MAX_WORK_FACTOR);
    let mut input = decryptor.decrypt(std::iter::once(&identity as &dyn Identity))?;
    let mut output = File::create(to)?;
    let mut chunk = vec![0; CHUNK];
    loop {
        // Only reading can find damage; an error in writing is about the phone.
        match input.read(&mut chunk).map_err(DecryptError::Io)? {
            0 => return Ok(()),
            n => output.write_all(&chunk[..n])?,
        }
    }
}

impl From<DecryptError> for BackupError {
    fn from(e: DecryptError) -> Self {
        match e {
            DecryptError::DecryptionFailed
            | DecryptError::KeyDecryptionFailed
            | DecryptError::NoMatchingKeys => Self::WrongPassword,
            DecryptError::ExcessiveWork { .. } | DecryptError::UnknownFormat => Self::Foreign,
            DecryptError::Io(e)
                if !matches!(
                    e.kind(),
                    ErrorKind::InvalidData | ErrorKind::UnexpectedEof | ErrorKind::Other
                ) =>
            {
                e.into()
            }
            _ => Self::Damaged,
        }
    }
}
