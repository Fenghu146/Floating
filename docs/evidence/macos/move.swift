import Foundation
import CoreGraphics

let x = CGFloat((CommandLine.arguments[1] as NSString).doubleValue)
let y = CGFloat((CommandLine.arguments[2] as NSString).doubleValue)
let point = CGPoint(x: x, y: y)
guard let move = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: point, mouseButton: .left) else { exit(1) }
move.post(tap: .cghidEventTap)
usleep(120000)
print("MOVE \(x),\(y)")
