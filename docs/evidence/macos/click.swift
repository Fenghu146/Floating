import Foundation
import CoreGraphics

let x = CGFloat((CommandLine.arguments[1] as NSString).doubleValue)
let y = CGFloat((CommandLine.arguments[2] as NSString).doubleValue)
let point = CGPoint(x: x, y: y)
if let move = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: point, mouseButton: .left) {
    move.post(tap: .cghidEventTap)
    usleep(80000)
}
guard let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: point, mouseButton: .left),
      let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: point, mouseButton: .left) else {
    print("CGEvent creation failed")
    exit(1)
}
down.post(tap: .cghidEventTap)
usleep(60000)
up.post(tap: .cghidEventTap)
print("CLICK \(x),\(y)")
