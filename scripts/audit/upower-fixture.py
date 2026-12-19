"""Synthetic UPower service for the audit's private D-Bus session."""

import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

SERVICE = "org.freedesktop.UPower"
ROOT = "/org/freedesktop/UPower"
DEVICE = SERVICE + ".Device"
CONTROL = "dev.krauser.volt.Audit"
BAT0 = ROOT + "/devices/battery_BAT0"
BAT1 = ROOT + "/devices/battery_BAT1"
DISPLAY = ROOT + "/devices/DisplayDevice"


class PowerDevice(dbus.service.Object):
    def __init__(self, bus, path, percent, full, design, state):
        super().__init__(bus, path)
        self.props = dict(
            Type=dbus.UInt32(2), PowerSupply=True, IsPresent=True,
            Percentage=dbus.Double(percent), Energy=dbus.Double(full * percent / 100),
            EnergyFull=dbus.Double(full), EnergyFullDesign=dbus.Double(design),
            Capacity=dbus.Double(full * 100 / design), ChargeCycles=dbus.Int32(42),
            State=dbus.UInt32(state), TimeToEmpty=dbus.Int64(3600),
            TimeToFull=dbus.Int64(0), UpdateTime=dbus.UInt64(int(time.time())),
        )

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return self.props if interface == DEVICE else {}

    @dbus.service.signal("org.freedesktop.DBus.Properties", signature="sa{sv}as")
    def PropertiesChanged(self, interface, changed, invalidated):
        pass

    def update(self, percent, state, age):
        change = dict(
            Percentage=dbus.Double(percent), State=dbus.UInt32(state),
            UpdateTime=dbus.UInt64(int(time.time()) - age),
        )
        self.props.update(change)
        self.PropertiesChanged(DEVICE, change, [])


class PowerService(dbus.service.Object):
    def __init__(self, bus):
        self.bus = bus
        self.control = dbus.service.BusName(CONTROL, bus=bus)
        super().__init__(bus, ROOT)
        self.first = PowerDevice(bus, BAT0, 80, 50, 50, 5)
        self.second = PowerDevice(bus, BAT1, 50, 30, 50, 2)
        self.display = PowerDevice(bus, DISPLAY, 69, 80, 100, 2)
        self.paths = [BAT0, BAT1]
        self.bus.request_name(SERVICE)

    @dbus.service.method(SERVICE, out_signature="ao")
    def EnumerateDevices(self):
        return self.paths

    @dbus.service.method(SERVICE, out_signature="o")
    def GetDisplayDevice(self):
        return DISPLAY

    @dbus.service.signal(SERVICE, signature="o")
    def DeviceRemoved(self, path):
        pass

    @dbus.service.method(CONTROL, in_signature="du", out_signature="")
    def Change(self, percent, age):
        self.first.update(percent, 2, age)
        self.display.update(percent, 2, age)

    @dbus.service.method(CONTROL)
    def Remove(self):
        self.paths.remove(BAT1)
        self.DeviceRemoved(BAT1)

    @dbus.service.method(CONTROL, in_signature="b")
    def Available(self, available):
        if available:
            self.bus.request_name(SERVICE)
        else:
            self.bus.release_name(SERVICE)


class SleepService(dbus.service.Object):
    def __init__(self, bus):
        self.name = dbus.service.BusName("org.freedesktop.login1", bus=bus)
        super().__init__(self.name, "/org/freedesktop/login1")

    @dbus.service.signal("org.freedesktop.login1.Manager", signature="b")
    def PrepareForSleep(self, sleeping):
        pass

    @dbus.service.method(CONTROL, in_signature="b")
    def Sleep(self, sleeping):
        self.PrepareForSleep(sleeping)


DBusGMainLoop(set_as_default=True)
bus = dbus.SessionBus()
service = PowerService(bus)
sleep = SleepService(bus)
GLib.MainLoop().run()
