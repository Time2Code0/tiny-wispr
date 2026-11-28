use objc2::AnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

use crate::icons::ICON_SIZE;

/// The icon of the installed app with this bundle id, at [`ICON_SIZE`]
/// points, as PNG.
pub(crate) fn icon_png(bundle_id: &str) -> Option<Vec<u8>> {
    let workspace = NSWorkspace::sharedWorkspace();
    let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
    let path = url.path()?;
    let image = workspace.iconForFile(&path);
    let size = NSSize::new(f64::from(ICON_SIZE), f64::from(ICON_SIZE));
    image.setSize(size);
    let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), size);
    // SAFETY: `rect` outlives the call; no context or hints are passed.
    let cg_image = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg_image);
    // SAFETY: an empty properties dictionary is valid for PNG.
    let data = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(data.to_vec())
}
