//! App preferences, read and written the way apps themselves do it.
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSData, NSPropertyListFormat, NSPropertyListMutabilityOptions, NSPropertyListSerialization, NSString,
};
use undertone_core::Result;

/// The settings every app shares.
pub const GLOBAL: &str = "kCFPreferencesAnyApplication";

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFPreferencesCopyAppValue(key: &NSString, app: &NSString) -> *mut AnyObject;
    fn CFPreferencesSetAppValue(key: &NSString, value: *const AnyObject, app: &NSString);
    fn CFPreferencesAppSynchronize(app: &NSString) -> bool;
}

pub fn get(domain: &str, key: &str) -> Result<Option<plist::Value>> {
    let (domain, key) = (NSString::from_str(domain), NSString::from_str(key));
    let value = unsafe {
        CFPreferencesAppSynchronize(&domain);
        Retained::from_raw(CFPreferencesCopyAppValue(&key, &domain))
    };
    let Some(value) = value else { return Ok(None) };
    let data = unsafe {
        NSPropertyListSerialization::dataWithPropertyList_format_options_error(
            &value,
            NSPropertyListFormat::BinaryFormat_v1_0,
            0,
        )
    };
    let data = data.map_err(|e| e.localizedDescription().to_string())?;
    plist::Value::from_reader(std::io::Cursor::new(data.to_vec())).map(Some).map_err(|e| e.to_string())
}

pub fn set(domain: &str, key: &str, value: Option<&plist::Value>) -> Result<()> {
    let (domain, key) = (NSString::from_str(domain), NSString::from_str(key));
    let object = match value {
        None => None,
        Some(value) => {
            let mut bytes = Vec::new();
            value.to_writer_binary(&mut bytes).map_err(|e| e.to_string())?;
            let object = unsafe {
                NSPropertyListSerialization::propertyListWithData_options_format_error(
                    &NSData::with_bytes(&bytes),
                    NSPropertyListMutabilityOptions(0),
                    std::ptr::null_mut(),
                )
            };
            Some(object.map_err(|e| e.localizedDescription().to_string())?)
        }
    };
    let pointer = object.as_deref().map_or(std::ptr::null(), std::ptr::from_ref);
    let saved = unsafe {
        CFPreferencesSetAppValue(&key, pointer.cast(), &domain);
        CFPreferencesAppSynchronize(&domain)
    };
    saved.then_some(()).ok_or_else(|| "macOS didn't save the setting".into())
}
