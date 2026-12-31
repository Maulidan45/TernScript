#!/usr/bin/env python3
"""Build a local VSIX from the dependency-free extension files (not publish)."""
import json,pathlib,zipfile,xml.etree.ElementTree as ET
root=pathlib.Path(__file__).resolve().parents[1];src=root/"editors/vscode";pkg=json.loads((src/"package.json").read_text())
name=pkg["name"];version=pkg["version"];publisher=pkg["publisher"]
manifest=f'''<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
<Metadata><Identity Language="en-US" Id="{name}" Version="{version}" Publisher="{publisher}"/><DisplayName>TernScript</DisplayName><Description xml:space="preserve">TernScript local language tooling and file icon</Description><Icon>extension/icons/tern-dark.png</Icon><Categories>Programming Languages</Categories><Properties><Property Id="Microsoft.VisualStudio.Code.Engine" Value="{pkg["engines"]["vscode"]}"/></Properties></Metadata>
<Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
<Dependencies/><Assets><Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/><Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true"/><Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/icons/tern-dark.png" Addressable="true"/></Assets>
</PackageManifest>'''
types='''<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="png" ContentType="image/png"/><Default Extension="json" ContentType="application/json"/><Default Extension="js" ContentType="application/javascript"/><Default Extension="md" ContentType="text/markdown"/><Default Extension="vsixmanifest" ContentType="text/xml"/><Override PartName="/extension/LICENSE" ContentType="text/plain"/></Types>'''
ET.fromstring(manifest);ET.fromstring(types)
out=root/"dist"/f"ternscript-{version}.vsix";out.parent.mkdir(exist_ok=True)
with zipfile.ZipFile(out,"w",zipfile.ZIP_DEFLATED) as z:
 z.writestr("extension.vsixmanifest",manifest);z.writestr("[Content_Types].xml",types)
 for p in sorted(src.rglob("*")):
  if p.is_file():z.write(p,"extension/"+p.relative_to(src).as_posix())
with zipfile.ZipFile(out) as z:assert z.testzip() is None;assert json.loads(z.read("extension/package.json"))["name"]=="ternscript"
print(out.name,out.stat().st_size,"bytes; local VSIX XML/ZIP verified")
