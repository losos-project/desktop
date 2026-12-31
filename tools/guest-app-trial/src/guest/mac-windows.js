// The windows on a Mac's screen that aren't the system's own, one on each
// line: the process, a tab and the app's name. Titles need a permission.
ObjC.import("AppKit");
ObjC.import("CoreGraphics");

function run() {
  const listed = $.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, 0);
  const lines = [];
  for (const window of ObjC.deepUnwrap(ObjC.castRefToObject(listed))) {
    const { Width: width, Height: height } = window.kCGWindowBounds;
    if (window.kCGWindowLayer !== 0 || width < 50 || height < 50) continue;
    const pid = window.kCGWindowOwnerPID;
    const app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(pid);
    const place = app.js && app.bundleURL.js ? app.bundleURL.path.js : "";
    if (!place.startsWith("/System/")) lines.push(`${pid}\t${window.kCGWindowOwnerName}`);
  }
  return lines.join("\n");
}
