import Foundation
import ApplicationServices

let x = CGFloat((CommandLine.arguments[1] as NSString).doubleValue)
let y = CGFloat((CommandLine.arguments[2] as NSString).doubleValue)
let point = CGPoint(x: x, y: y)
let system = AXUIElementCreateSystemWide()
var element: AXUIElement?
let status = AXUIElementCopyElementAtPosition(system, Float(x), Float(y), &element)
print("AX hit status=\(status.rawValue) point=(\(x),\(y))")
if let e = element {
    func value(_ a: String) -> String {
        var raw: CFTypeRef?
        guard AXUIElementCopyAttributeValue(e, a as CFString, &raw) == .success else { return "?" }
        return "\(raw)"
    }
    print("role=\(value(kAXRoleAttribute)) title=\(value(kAXTitleAttribute)) description=\(value(kAXDescriptionAttribute))")
    var pid: pid_t = 0
    AXUIElementGetPid(e, &pid)
    print("pid=\(pid)")
}
