import AppKit
import CoreGraphics

for (i, screen) in NSScreen.screens.enumerated() {
    let f = screen.frame
    let v = screen.visibleFrame
    let ins = screen.safeAreaInsets
    print("SCREEN[\(i)] name=\(screen.localizedName) frame=\(Int(f.origin.x)),\(Int(f.origin.y)) \(Int(f.width))x\(Int(f.height)) visible=\(Int(v.origin.x)),\(Int(v.origin.y)) \(Int(v.width))x\(Int(v.height)) scale=\(screen.backingScaleFactor) safeAreaInsets.top=\(ins.top) bottom=\(ins.bottom) left=\(ins.left) right=\(ins.right) main=\(screen == NSScreen.main)")
}

guard let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else {
    print("WINDOW_LIST= nil")
    exit(1)
}
for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? "?"
    let name = w[kCGWindowName as String] as? String ?? "?"
    let layer = w[kCGWindowLayer as String] as? Int ?? -999
    let bounds = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let pid = w[kCGWindowOwnerPID as String] as? Int ?? -1
    let alpha = w[kCGWindowAlpha as String] as? Double ?? -1
    let onscreen = w[kCGWindowIsOnscreen as String] as? Bool ?? false
    let number = w[kCGWindowNumber as String] as? Int ?? -1
    print("WINDOW number=\(number) owner=\(owner) pid=\(pid) layer=\(layer) name=\(name) alpha=\(alpha) onscreen=\(onscreen) bounds=\(bounds)")
}
