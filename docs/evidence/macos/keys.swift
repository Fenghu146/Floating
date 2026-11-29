import Foundation
import CoreGraphics

let keyCode = CGKeyCode(CommandLine.arguments[1])!
var flags: CGEventFlags = []
for argument in CommandLine.arguments.dropFirst(2) {
    switch argument {
    case "control": flags.insert(.maskControl)
    case "command": flags.insert(.maskCommand)
    case "option": flags.insert(.maskAlternate)
    case "shift": flags.insert(.maskShift)
    default: break
    }
}
guard let down = CGEvent(keyboardEventSource: nil, virtualKey: keyCode, keyDown: true),
      let up = CGEvent(keyboardEventSource: nil, virtualKey: keyCode, keyDown: false) else { exit(1) }
down.flags = flags
up.flags = flags
down.post(tap: .cghidEventTap)
usleep(60000)
up.post(tap: .cghidEventTap)
print("KEY \(keyCode) flags=\(flags.rawValue)")
