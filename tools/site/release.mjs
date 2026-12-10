// Download facts from the qualified 0.10.7 packages.
export const release = Object.freeze({
  "version": "0.10.7",
  "doi": "10.5281/zenodo.24246123",
  "source": "bf8b9f489867e0a3486dbd4bb880fe6d83ed8793",
  "url": "https://github.com/uvar-apps/eigenvista/releases/tag/v0.10.7",
  "base": "https://github.com/uvar-apps/eigenvista/releases/download/v0.10.7/",
  "stem": "EigenVista-0.10.7-apple-silicon-20261210T134524Z-bf8b9f4",
  "zipBytes": 84306461,
  "zipSha256": "b140c697e684b33ff7b3d66f0cf184cc1480084b0ee250672071d813253450bf",
  "platform": "Apple Silicon Mac",
  "minimumMacOS": "13.0",
  "linux": {
    "stem": "EigenVista-0.10.7-linux-x86_64-20261210T134524Z-bf8b9f4",
    "archiveBytes": 84795525,
    "archiveSha256": "e00464709b805c30752fc3c406bf9dd502ed198f415c5072b2affa3be2fcf3cc",
    "source": "bf8b9f489867e0a3486dbd4bb880fe6d83ed8793",
    "target": "x86_64-unknown-linux-gnu",
    "distribution": "CachyOS",
    "glibc": "2.44",
    "webkitGTK": "2.54.1"
  },
  "windows": {
    "installer": "EigenVista_0.10.7_x64-setup.exe",
    "installerBytes": 6131638,
    "installerSha256": "286c941b8ae0b07aa967ccc79eaac9c5ce394b1fac172310229bad03b7caddd0",
    "buildInfo": "EigenVista_0.10.7_windows_x64-build-info.json",
    "sourceArchive": "EigenVista_0.10.7_windows_x64-source.tar.gz",
    "source": "bf8b9f489867e0a3486dbd4bb880fe6d83ed8793",
    "target": "x86_64-pc-windows-msvc",
    "signing": "unsigned",
    "aiConnector": true
  }
});

export const connectorPlatforms = release.windows?.aiConnector
  ? "Mac, Linux and Windows"
  : release.linux ? "Mac and Linux" : "Mac";
