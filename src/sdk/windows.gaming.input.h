#pragma once
#include <windows.devices.power.h>

namespace ABI::Windows::Gaming::Input {
struct IRawGameController : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE get_AxisCount(INT32* value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_ButtonCount(INT32* value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_ForceFeedbackMotors(IInspectable** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_HardwareProductId(UINT16* value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_HardwareVendorId(UINT16* value) = 0;
    // Дальше идут методы, которые не нужны.
};
struct IRawGameController2 : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE get_SimpleHapticsControllers(IInspectable** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_NonRoamableId(HSTRING* value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_DisplayName(HSTRING* value) = 0;
};
struct IGameControllerBatteryInfo : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE TryGetBatteryReport(ABI::Windows::Devices::Power::IBatteryReport** result) = 0;
};
}

struct __FIVectorView_1_Windows__CGaming__CInput__CRawGameController : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE GetAt(UINT32 index, ABI::Windows::Gaming::Input::IRawGameController** item) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_Size(UINT32* size) = 0;
};

namespace ABI::Windows::Gaming::Input {
struct IRawGameControllerStatics : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE add_RawGameControllerAdded(IInspectable* handler, EventRegistrationToken* token) = 0;
    virtual HRESULT STDMETHODCALLTYPE remove_RawGameControllerAdded(EventRegistrationToken token) = 0;
    virtual HRESULT STDMETHODCALLTYPE add_RawGameControllerRemoved(IInspectable* handler, EventRegistrationToken* token) = 0;
    virtual HRESULT STDMETHODCALLTYPE remove_RawGameControllerRemoved(EventRegistrationToken token) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_RawGameControllers(__FIVectorView_1_Windows__CGaming__CInput__CRawGameController** value) = 0;
};
}

__CRT_UUID_DECL(ABI::Windows::Gaming::Input::IRawGameControllerStatics, 0xeb8d0792, 0xe95a, 0x4b19, 0xaf, 0xc7, 0x0a, 0x59, 0xf8, 0xbf, 0x75, 0x9e)
__CRT_UUID_DECL(ABI::Windows::Gaming::Input::IRawGameController2, 0x43c0c035, 0xbb73, 0x4756, 0xa7, 0x87, 0x3e, 0xd6, 0xbe, 0xa6, 0x17, 0xbd)
__CRT_UUID_DECL(ABI::Windows::Gaming::Input::IGameControllerBatteryInfo, 0xdcecc681, 0x3963, 0x4da6, 0x95, 0x5d, 0x55, 0x3f, 0x3b, 0x6f, 0x61, 0x61)
