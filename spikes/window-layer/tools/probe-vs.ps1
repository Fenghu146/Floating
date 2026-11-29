$vs = 'C:\Program Files\Microsoft Visual Studio\2022'
Get-ChildItem -LiteralPath $vs -Directory -ErrorAction SilentlyContinue | ForEach-Object { "edition=$($_.Name)" }
Get-ChildItem -LiteralPath "$vs\Community\VC\Tools\MSVC" -Directory -ErrorAction SilentlyContinue | ForEach-Object { "msvc=$($_.FullName)" }
Get-ChildItem -LiteralPath "$vs\Professional\VC\Tools\MSVC" -Directory -ErrorAction SilentlyContinue | ForEach-Object { "msvc=$($_.FullName)" }
Get-ChildItem -LiteralPath "$vs\BuildTools\VC\Tools\MSVC" -Directory -ErrorAction SilentlyContinue | ForEach-Object { "msvc=$($_.FullName)" }
Get-ChildItem -Path 'C:\Program Files (x86)\Windows Kits\10\Lib' -Directory -ErrorAction SilentlyContinue | Select-Object -First 5 -ExpandProperty Name
