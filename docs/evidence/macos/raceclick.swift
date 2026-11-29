import Foundation
import CoreGraphics

let x = CGFloat((CommandLine.arguments[1] as NSString).doubleValue)
let y = CGFloat((CommandLine.arguments[2] as NSString).doubleValue)
let point = CGPoint(x: x, y: y)
guard let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: point, mouseButton: .left),
      let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: point, mouseButton: .left) else { exit(1) }
down.post(tap: .cghidEventTap)
up.post(tap: .cghidEventTap)
print("RACE_CLICK \(x),\(y)")
