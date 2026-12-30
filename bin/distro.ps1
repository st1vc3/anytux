# The name of the desktop's distro: one from before Anytux had this name keeps
# its own, as in crates/launcher/src/main.rs.
$env:WSL_UTF8 = '1'; $all = @(wsl.exe --list --quiet)
if ($all -notcontains 'anytux-arch' -and $all -contains 'winarny-arch') { 'winarny-arch' } else { 'anytux-arch' }
