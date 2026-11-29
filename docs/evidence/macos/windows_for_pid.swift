import Foundation
import CoreGraphics

let pid = Int32(CommandLine.arguments[1])!
guard let list = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as? [[String: Any]] else { exit(1) }
for w in list {
    let ownerPid = w[kCGWindowOwnerPID as String] as? Int32 ?? -1
    if ownerPid != pid { continue }
    let name = w[kCGWindowName as String] as? String ?? "?"
    let layer = w[kCGWindowLayer as String] as? Int ?? -999
    let bounds = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    let number = w[kCGWindowNumber as String] as? Int ?? -1
    let onscreen = w[kCGWindowIsOnscreen as String] as? Bool ?? false
    let alpha = w[kCGWindowAlpha as String] as? Double ?? -1
    print("PID=\(pid) number=\(number) name=\(name) layer=\(layer) alpha=\(alpha) onscreen=\(onscreen) bounds=\(bounds)")
}
