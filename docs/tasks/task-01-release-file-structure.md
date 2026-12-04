# Task 01 — Clean Up Release File Structure

**Complexity**: Low — YAML + pubxml edits only
**Model**: Small model OK

## Goal

The portable release zip currently dumps every DLL alongside `ToastBar.exe`.
Switch both portable and installer builds to **single-file publish** so all
managed DLLs are bundled into the exe, resulting in clean release artifacts.

Expected portable zip layout after fix:
```
ToastBar-x.y.z/
  ToastBar.exe        ← single self-contained exe (~120 MB)
  Cleanup.cmd
```

## Files to Edit

| File | Change |
|------|--------|
| `Properties/PublishProfiles/portable.pubxml` | Add `<PublishSingleFile>true</PublishSingleFile>` |
| `Properties/PublishProfiles/installer.pubxml` | Same addition |
| `.github/workflows/release.yml` | Simplify the "Package portable zip" step |

## Steps

### Step 1 — Update `portable.pubxml`

Open `Properties/PublishProfiles/portable.pubxml` and add the line:

```xml
<PublishSingleFile>true</PublishSingleFile>
```

inside the existing `<PropertyGroup>`. Final file should look like:

```xml
<?xml version="1.0" encoding="utf-8"?>
<Project>
  <PropertyGroup>
    <Configuration>Release</Configuration>
    <Platform>x64</Platform>
    <PublishDir>publish\portable\</PublishDir>
    <PublishProtocol>FileSystem</PublishProtocol>
    <RuntimeIdentifier>win-x64</RuntimeIdentifier>
    <SelfContained>true</SelfContained>
    <PublishSingleFile>true</PublishSingleFile>
    <PublishReadyToRun>false</PublishReadyToRun>
  </PropertyGroup>
</Project>
```

### Step 2 — Update `installer.pubxml`

Open `Properties/PublishProfiles/installer.pubxml` and add the same line:

```xml
<PublishSingleFile>true</PublishSingleFile>
```

### Step 3 — Update `release.yml` packaging step

Find the step named **"Package portable zip"** in `.github/workflows/release.yml`
(around line 66). Replace the `Copy-Item publish/portable/*` line so it copies
only `ToastBar.exe` and `Cleanup.cmd`:

```yaml
- name: Package portable zip
  shell: pwsh
  run: |
    $ver = '${{ steps.version.outputs.version }}'
    $folder = "ToastBar-$ver"
    $staging = "publish/staging/$folder"
    New-Item -ItemType Directory -Force -Path $staging | Out-Null
    Copy-Item publish/portable/ToastBar.exe $staging
    Copy-Item portable/Cleanup.cmd $staging
    Compress-Archive -Path "publish/staging/$folder" -DestinationPath "dist/ToastBar-$ver-Portable.zip"
```

## Verification Checklist

- [ ] `dotnet publish ToastBar.csproj /p:PublishProfile=portable -c Release` produces only `ToastBar.exe` (+ `ToastBar.pdb` optionally) in `publish/portable/`
- [ ] `dotnet publish ToastBar.csproj /p:PublishProfile=installer -c Release` produces only `ToastBar.exe` in `publish/installer/`
- [ ] The resulting zip contains exactly `ToastBar.exe` and `Cleanup.cmd`
- [ ] `ToastBar.exe` runs correctly after extraction

## Notes

- Single-file publish embeds all managed DLLs. The exe will be larger (~120 MB) but portable.
- Native Windows DLLs (e.g. `msvcp140.dll`) are NOT embedded; they are expected to be present on the OS. For Windows 10/11 this is always true.
- If a future task requires keeping DLLs separate, use `probing paths` in `.runtimeconfig.json` instead.
