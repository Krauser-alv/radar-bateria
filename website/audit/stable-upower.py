"""Private D-Bus fixture for the installed Linux 1.2.0 screenshot audit."""
import os
import time
import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

def label(es, en):
    return en if os.environ.get("RADAR_CAPTURE_LANGUAGE") == "en" else es


SERVICE = "org.freedesktop.UPower"
ROOT = "/org/freedesktop/UPower"
DEVICE = SERVICE + ".Device"


class PowerDevice(dbus.service.Object):
    def __init__(self, bus, path, name, kind, percent, full, design, state, supply):
        super().__init__(bus, path)
        self.props = dict(
            Type=dbus.UInt32(kind), PowerSupply=supply, IsPresent=True,
            Model=name, Percentage=dbus.Double(percent), Energy=dbus.Double(full * percent / 100),
            EnergyFull=dbus.Double(full), EnergyFullDesign=dbus.Double(design),
            Capacity=dbus.Double(full * 100 / design), ChargeCycles=dbus.Int32(42),
            State=dbus.UInt32(state), TimeToEmpty=dbus.Int64(3600),
            TimeToFull=dbus.Int64(0), UpdateTime=dbus.UInt64(int(time.time())),
        )

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        if interface != DEVICE:
            return {}
        self.props["UpdateTime"] = dbus.UInt64(int(time.time()))
        return self.props


class PowerService(dbus.service.Object):
    def __init__(self, bus):
        super().__init__(bus, ROOT)
        fixtures = [
            ("battery_BAT0","Batería principal",2,80,50,50,5,True),
            ("battery_BAT1","Batería secundaria",2,50,30,50,2,True),
            ("gaming_input_Xbox",label("Mando Xbox", "Xbox controller"),12,19,0,1,2,False),
            ("headset_G733",label("Audífonos inalámbricos", "Wireless headset"),17,82,0,1,2,False),
            ("mouse_Radar",label("Ratón inalámbrico", "Wireless mouse"),5,55,0,1,2,False),
            ("keyboard_Radar",label("Teclado inalámbrico", "Wireless keyboard"),6,74,0,1,2,False),
        ]
        self.devices = [PowerDevice(bus, ROOT+"/devices/"+f[0], *f[1:]) for f in fixtures]
        self.display = PowerDevice(bus, ROOT+"/devices/DisplayDevice","Sistema",2,69,80,100,2,True)
        self.paths = [ROOT+"/devices/"+f[0] for f in fixtures]
        bus.request_name(SERVICE)

    @dbus.service.method(SERVICE, out_signature="ao")
    def EnumerateDevices(self):
        return self.paths

    @dbus.service.method(SERVICE, out_signature="o")
    def GetDisplayDevice(self):
        return ROOT+"/devices/DisplayDevice"


DBusGMainLoop(set_as_default=True)
service = PowerService(dbus.SessionBus())
GLib.MainLoop().run()
