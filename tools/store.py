"""Makes the package for the Microsoft Store.

    python tools/store.py <built> <out>        <built> holds x64/ and arm64/, each with gyre.exe and gyre_menu.dll

It writes one .msix for each processor and one .msixbundle with both, which is what the Partner Center wants. Nothing is
signed: Microsoft does that after its check. The names in tools/store/identity.json have to be the ones the Partner
Center shows under "Product identity". They are no secret, every installed copy shows them.

To try it on a PC in developer mode, without the Store:  Add-AppxPackage -Register <out>/x64/AppxManifest.xml
"""
import glob, json, os, re, shutil, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
read = lambda f: open(f"{ROOT}/{f}", encoding="utf-8").read()
# the same number stands in crates/gyre-menu/src/lib.rs
MENU = "7b0c1f52-6d0e-4c58-9a37-5e1f0a6c9d21"
KINDS = ("Gif", "Image", "Video", "Audio", "Pdf", "Doc", "Slides", "Sheet", "Subs")


def endings():
    """What Gyre offers itself for under "Open with", from the table in kind.rs."""
    rows = re.findall(r'\((\w+), "([a-z0-9 ]+)"\)', read("crates/gyre-tools/src/kind.rs"))
    return list(dict.fromkeys(e for k, list_ in rows if k in KINDS for e in list_.split()))


def manifest(processor):
    me, version = json.loads(read("tools/store/identity.json")), re.search(r'^version = "(\d+\.\d+\.\d+)"', read("Cargo.toml"), re.M)[1]
    types = "".join(f"<uap:FileType>.{e}</uap:FileType>" for e in endings())
    return f"""<?xml version="1.0" encoding="utf-8"?>
<Package xmlns="http://schemas.microsoft.com/appx/manifest/foundation/windows10"
  xmlns:uap="http://schemas.microsoft.com/appx/manifest/uap/windows10" xmlns:uap3="http://schemas.microsoft.com/appx/manifest/uap/windows10/3"
  xmlns:com="http://schemas.microsoft.com/appx/manifest/com/windows10" xmlns:desktop="http://schemas.microsoft.com/appx/manifest/desktop/windows10"
  xmlns:desktop4="http://schemas.microsoft.com/appx/manifest/desktop/windows10/4" xmlns:desktop5="http://schemas.microsoft.com/appx/manifest/desktop/windows10/5"
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  IgnorableNamespaces="uap uap3 com desktop desktop4 desktop5 rescap">
  <Identity Name="{me['name']}" Publisher="{me['publisher']}" Version="{version}.0" ProcessorArchitecture="{processor}"/>
  <Properties>
    <DisplayName>Gyre</DisplayName>
    <PublisherDisplayName>{me['shown']}</PublisherDisplayName>
    <Logo>images\\Store.png</Logo>
  </Properties>
  <Dependencies><TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.18362.0" MaxVersionTested="10.0.26100.0"/></Dependencies>
  <Resources><Resource Language="en-US"/><Resource Language="fr-FR"/></Resources>
  <Applications>
    <Application Id="Gyre" Executable="gyre.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="Gyre" Description="Drag a file, press Shift, and a wheel converts it." BackgroundColor="transparent"
        Square150x150Logo="images\\Tile.png" Square44x44Logo="images\\App.png">
        <uap:DefaultTile Wide310x150Logo="images\\Wide.png" Square71x71Logo="images\\Small.png" Square310x310Logo="images\\Large.png"/>
      </uap:VisualElements>
      <Extensions>
        <desktop:Extension Category="windows.startupTask" Executable="gyre.exe" EntryPoint="Windows.FullTrustApplication">
          <desktop:StartupTask TaskId="Gyre" Enabled="false" DisplayName="Gyre"/>
        </desktop:Extension>
        <uap3:Extension Category="windows.appExecutionAlias" Executable="gyre.exe" EntryPoint="Windows.FullTrustApplication">
          <uap3:AppExecutionAlias><desktop:ExecutionAlias Alias="gyre.exe"/></uap3:AppExecutionAlias>
        </uap3:Extension>
        <uap3:Extension Category="windows.protocol">
          <uap3:Protocol Name="gyre" Parameters="--link &quot;%1&quot;"><uap:DisplayName>Gyre</uap:DisplayName></uap3:Protocol>
        </uap3:Extension>
        <uap3:Extension Category="windows.fileTypeAssociation">
          <uap3:FileTypeAssociation Name="files" Parameters="--open &quot;%1&quot;" MultiSelectModel="Player">
            <uap:SupportedFileTypes>{types}</uap:SupportedFileTypes>
          </uap3:FileTypeAssociation>
        </uap3:Extension>
        <com:Extension Category="windows.comServer">
          <com:ComServer><com:SurrogateServer DisplayName="Gyre in the right click menu">
            <com:Class Id="{MENU}" Path="gyre_menu.dll" ThreadingModel="STA"/>
          </com:SurrogateServer></com:ComServer>
        </com:Extension>
        <desktop4:Extension Category="windows.fileExplorerContextMenus">
          <desktop4:FileExplorerContextMenus>
            <desktop4:ItemType Type="*"><desktop4:Verb Id="Gyre" Clsid="{MENU}"/></desktop4:ItemType>
            <desktop5:ItemType Type="Directory"><desktop5:Verb Id="Gyre" Clsid="{MENU}"/></desktop5:ItemType>
          </desktop4:FileExplorerContextMenus>
        </desktop4:Extension>
      </Extensions>
    </Application>
  </Applications>
  <Capabilities>
    <Capability Name="internetClient"/><Capability Name="internetClientServer"/><Capability Name="privateNetworkClientServer"/>
    <rescap:Capability Name="runFullTrust"/>
  </Capabilities>
</Package>
"""


def pictures(folder):
    from PIL import Image
    os.makedirs(folder)
    logo = Image.open(f"{ROOT}/site/media/icon-512.png").convert("RGBA")

    def one(name, w, h, part):
        o, n = Image.new("RGBA", (w, h), (0, 0, 0, 0)), round(min(w, h) * part)
        o.alpha_composite(logo.resize((n, n), Image.LANCZOS), ((w - n) // 2, (h - n) // 2))
        o.save(f"{folder}/{name}.png", optimize=True)
    for name, w, h, part in (("Tile", 150, 150, 0.66), ("Wide", 310, 150, 0.66), ("Small", 71, 71, 0.72), ("Large", 310, 310, 0.6), ("Store", 50, 50, 1), ("App", 44, 44, 1)):
        for scale in (100, 200) if name != "Large" else (100,):
            one(f"{name}.scale-{scale}", w * scale // 100, h * scale // 100, part)
    # the task bar and lists: the wheel itself, without a coloured square behind it
    for n in (16, 20, 24, 32, 40, 48, 64, 256):
        for form in ("", "_altform-unplated", "_altform-lightunplated"):
            one(f"App.targetsize-{n}{form}", n, n, 1)


def kit(name):
    found = sorted(glob.glob(rf"C:\Program Files (x86)\Windows Kits\10\bin\10.*\x64\{name}.exe"))
    return found[-1] if found else sys.exit(f"{name}.exe comes with the Windows SDK, which is not here")


def run(*a):
    r = subprocess.run(a, capture_output=True, text=True, errors="replace")
    if r.returncode: sys.exit(r.stdout[-3000:] + r.stderr[-1000:])


def make(built, out):
    there = [p for p in ("x64", "arm64") if os.path.exists(f"{built}/{p}/gyre.exe")]
    if not there: sys.exit(f"There is no x64/gyre.exe in {built}")
    if os.path.exists(out): sys.exit(f"{out} is there already")
    os.makedirs(f"{out}/both")
    for p in there:
        d = f"{out}/{p}"
        pictures(f"{d}/images")
        for f in ("gyre.exe", "gyre_menu.dll"): shutil.copy(f"{built}/{p}/{f}", d)
        shutil.copy(f"{ROOT}/LICENSE", f"{d}/LICENSE.txt")
        if os.path.exists(f"{built}/LICENCES.txt"): shutil.copy(f"{built}/LICENCES.txt", d)
        open(f"{d}/AppxManifest.xml", "w", encoding="utf-8", newline="\n").write(manifest(p))
        # the list that tells Windows which picture is for which size
        settings = f"{out}/{p}.pri.xml"
        run(kit("makepri"), "createconfig", "/cf", settings, "/dq", "en-US", "/pv", "10.0.0", "/o")
        # one list for all sizes, not one more package for big screens
        t = open(settings, encoding="utf-8-sig").read()
        open(settings, "w", encoding="utf-8").write(re.sub(r"<packaging>.*?</packaging>", "", t, flags=re.S))
        run(kit("makepri"), "new", "/pr", d, "/cf", settings, "/mn", f"{d}/AppxManifest.xml", "/of", f"{d}/resources.pri", "/o")
        os.remove(settings)
        run(kit("makeappx"), "pack", "/o", "/d", d, "/p", f"{out}/both/Gyre-{p}.msix")
    version = re.search(r'^version = "([\d.]+)"', read("Cargo.toml"), re.M)[1]
    run(kit("makeappx"), "bundle", "/o", "/bv", f"{version}.0", "/d", f"{out}/both", "/p", f"{out}/Gyre-{version}.msixbundle")
    print(f"{out}/Gyre-{version}.msixbundle", os.path.getsize(f"{out}/Gyre-{version}.msixbundle") // 1024, "KB for", " and ".join(there))


if __name__ == "__main__":
    make(*sys.argv[1:]) if len(sys.argv) == 3 else sys.exit(__doc__)
