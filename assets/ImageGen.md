# Az RZip alkalmazásikonja

A két fényes Csomag-változat a beépített ImageGen eszközzel készült. A világos kép az eredeti, a sötét annak szerkesztett változata. A négyzetes, 1024 × 1024 képpontos középső kivágások az [ikoncsomagban](RZip.icon/Assets/) találhatók.

Az [icon.json](RZip.icon/icon.json) rendeli a képeket a megjelenésekhez. A [csomagoló](../scripts/icon.sh) az Xcode actool eszközével állítja elő az Assets.car és az RZip.icns fájlokat. A macOS kezeli az alkalmazásikon megjelenését. A [kezdőablak](Images.xcassets/WelcomeIcon.imageset/) az ablak megjelenését követi. A README ugyanazokat a 256 képpontos előnézeteket használja. Ezek az actool által készített ICNS képekből származnak, mindig a megfelelő változatot használva alapértelmezettként.
