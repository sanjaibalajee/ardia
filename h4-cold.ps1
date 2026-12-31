Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class Cold {
  [DllImport("ntdll.dll")] static extern int NtSetSystemInformation(int c, ref int v, int n);
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool OpenProcessToken(IntPtr p, uint a, out IntPtr t);
  [DllImport("advapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool LookupPrivilegeValue(string s, string n, out long l);
  [StructLayout(LayoutKind.Sequential, Pack=1)] struct TP { public int c; public long l; public int a; }
  [DllImport("advapi32.dll", SetLastError=true)] static extern bool AdjustTokenPrivileges(IntPtr t, bool d, ref TP n, int l, IntPtr p, IntPtr r);
  [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
  static void Priv(string name){ IntPtr t; OpenProcessToken(GetCurrentProcess(), 0x28, out t); TP p; p.c=1; p.a=2; LookupPrivilegeValue(null, name, out p.l); AdjustTokenPrivileges(t,false,ref p,0,IntPtr.Zero,IntPtr.Zero); }
  public static string Purge(){ Priv("SeProfileSingleProcessPrivilege"); Priv("SeIncreaseQuotaPrivilege"); int e=2,f=3,s=4; int a=NtSetSystemInformation(80,ref e,4); int b=NtSetSystemInformation(80,ref f,4); int c=NtSetSystemInformation(80,ref s,4); return string.Format("purge {0:x} {1:x} {2:x}",a,b,c); }
}
"@
