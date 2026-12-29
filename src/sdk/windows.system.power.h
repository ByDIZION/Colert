#pragma once
// Замена заголовков WinRT, которых нет в поставке Zig. Только то, чем пользуется Battery Live.
// Порядок методов и идентификаторы сверены с пакетом Microsoft windows 0.58.
#include <windows.h>
#include <inspectable.h>
#include <eventtoken.h>

namespace ABI::Windows::System::Power {
enum BatteryStatus : INT32 {
    BatteryStatus_NotPresent = 0,
    BatteryStatus_Discharging = 1,
    BatteryStatus_Idle = 2,
    BatteryStatus_Charging = 3,
};
}
