# Oracle de iconos SOLO por texto: para cada fichero pide su HICON al shell
# (SHGetFileInfo), lo pinta y calcula estadisticas de color. No hace falta
# ver ninguna imagen: los numeros bastan para saber que cada APK muestra SU
# icono y no el generico.
#
#   powershell -File probe_icons.ps1 -Path a.apk,b.apk,c.txt
#
# Referencias conocidas (de verify_ico.ps1, pintando a 96x96):
#   parrots .ico  -> media (97.4,102.9,165.2)  89.8% colorful  234 distintos
#   ave      .ico -> media (235.4,118.9,44.9)  86.6% colorful   33 distintos
#   generico       -> media (226.7,226.3,225.8)  0% colorful     6 distintos

param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Path,
    [int]$Size = 96
)

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Core
$src = @"
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;

public class IconProbe {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
  public struct SHFILEINFO {
    public IntPtr hIcon; public int iIcon; public uint dwAttributes;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string szDisplayName;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst=80)] public string szTypeName;
  }

  [DllImport("shell32.dll", CharSet=CharSet.Unicode)]
  public static extern IntPtr SHGetFileInfo(string pszPath, uint dwFileAttributes,
      ref SHFILEINFO psfi, uint cbFileInfo, uint uFlags);

  [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr h);
  [DllImport("user32.dll")] public static extern bool DrawIconEx(IntPtr hdc, int x, int y,
      IntPtr hIcon, int w, int h, uint step, IntPtr f, uint flags);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();

  public static string Probe(string path, int size) {
    SHFILEINFO fi = new SHFILEINFO();
    // SHGFI_ICON | SHGFI_DISPLAYNAME | SHGFI_TYPENAME
    uint flags = 0x100u | 0x200u | 0x400u;
    SHGetFileInfo(path, 0, ref fi, (uint)Marshal.SizeOf(typeof(SHFILEINFO)), flags);

    string head = "iIcon=" + fi.iIcon + " type=[" + fi.szTypeName + "]";
    if (fi.hIcon == IntPtr.Zero) return head + "  NO_ICON";

    Bitmap bmp = new Bitmap(size, size);
    Graphics g = Graphics.FromImage(bmp);
    g.Clear(Color.FromArgb(255, 255, 255, 255));
    IntPtr hdc = g.GetHdc();
    DrawIconEx(hdc, 0, 0, fi.hIcon, size, size, 0, IntPtr.Zero, 0x3);
    g.ReleaseHdc(hdc);
    g.Dispose();

    long sr = 0, sg = 0, sb = 0;
    int colourful = 0, n = size * size;
    HashSet<int> distinct = new HashSet<int>();
    for (int y = 0; y < size; y++) {
      for (int x = 0; x < size; x++) {
        Color c = bmp.GetPixel(x, y);
        sr += c.R; sg += c.G; sb += c.B;
        int mx = c.R; if (c.G > mx) mx = c.G; if (c.B > mx) mx = c.B;
        int mn = c.R; if (c.G < mn) mn = c.G; if (c.B < mn) mn = c.B;
        if (mx - mn >= 20) colourful++;
        distinct.Add((c.R << 16) | (c.G << 8) | c.B);
      }
    }
    bmp.Dispose();
    DestroyIcon(fi.hIcon);

    double meanR = (double)sr / n, meanG = (double)sg / n, meanB = (double)sb / n;
    double pct = 100.0 * colourful / n;
    return head + "  media=(" + meanR.ToString("F1") + "," + meanG.ToString("F1") + ","
        + meanB.ToString("F1") + ")  colorful=" + pct.ToString("F1") + "%  distintos="
        + distinct.Count;
  }
}
"@
# -ReferencedAssemblies es obligatorio: sin el, Add-Type no referencia
# System.Drawing aunque se haya cargado arriba y Bitmap/Graphics no existen.
Add-Type -TypeDefinition $src -ReferencedAssemblies @('System', 'System.Core', 'System.Drawing')
[void][IconProbe]::SetProcessDPIAware()

# `powershell -File` entrega los argumentos como texto plano, asi que los dos
# paths llegan pegados por comas en una sola cadena.
$files = @($Path -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })

foreach ($p in $files) {
    if (-not (Test-Path -LiteralPath $p)) {
        Write-Output ("{0,-45} NO_EXISTE" -f $p)
        continue
    }
    $r = [IconProbe]::Probe($p, $Size)
    Write-Output ("{0,-45} {1}" -f [System.IO.Path]::GetFileName($p), $r)
}
