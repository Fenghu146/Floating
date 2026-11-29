import Foundation
import AppKit
import CoreGraphics
import ApplicationServices

let logURL = URL(fileURLWithPath: "/Users/fenghui/Amp/Floating/.amp/in/tapprobe/probe.log")
func emit(_ line: String) {
    let data = Data((line + "\n").utf8)
    if let handle = try? FileHandle(forWritingTo: logURL) {
        handle.seekToEndOfFile()
        handle.write(data)
        try? handle.close()
    } else {
        try? data.write(to: logURL)
    }
}

emit("PROBE_START trusted=\(AXIsProcessTrusted())")
let mask: CGEventMask = (1 << CGEventType.mouseMoved.rawValue) | (1 << CGEventType.leftMouseDown.rawValue)
emit("BEFORE_CREATE")
let tap = CGEvent.tapCreate(tap: .cghidEventTap, place: .headInsertEventTap, options: .listenOnly, eventsOfInterest: mask, callback: { _, type, event, _ in
    emit("EVENT type=\(type.rawValue) at=\(event.location)")
    return Unmanaged.passUnretained(event)
}, userInfo: nil)
emit("AFTER_CREATE tapnil=\(tap == nil)")
if tap != nil {
    let source = CFMachPortCreateRunLoopSource(kCFAllocatorDefault, tap, 0)
    CFRunLoopAddSource(CFRunLoopGetCurrent(), source, .commonModes)
    CGEvent.tapEnable(tap: tap!, enable: true)
    emit("WAIT_NO_MOUSE_5S")
    RunLoop.current.run(until: Date().addingTimeInterval(5))
    emit("WAIT_DONE trusted=\(AXIsProcessTrusted())")
    emit("POST_MOUSE_MOVED")
    CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: 600, y: 300), mouseButton: .left)?.post(tap: .cghidEventTap)
    RunLoop.current.run(until: Date().addingTimeInterval(3))
    emit("AFTER_EVENT trusted=\(AXIsProcessTrusted())")
}
