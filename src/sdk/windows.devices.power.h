#pragma once
#include <windows.system.power.h>

struct __FIReference_1_INT32 : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE get_Value(INT32* value) = 0;
};

namespace ABI::Windows::Devices::Power {
struct IBatteryReport : IInspectable {
    virtual HRESULT STDMETHODCALLTYPE get_ChargeRateInMilliwatts(__FIReference_1_INT32** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_DesignCapacityInMilliwattHours(__FIReference_1_INT32** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_FullChargeCapacityInMilliwattHours(__FIReference_1_INT32** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_RemainingCapacityInMilliwattHours(__FIReference_1_INT32** value) = 0;
    virtual HRESULT STDMETHODCALLTYPE get_Status(ABI::Windows::System::Power::BatteryStatus* value) = 0;
};
}
