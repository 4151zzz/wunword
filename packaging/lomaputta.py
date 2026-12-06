"""Put KhianKrub's interface font, Lomaputta (โลมาบุตร), into a program's `fonts` folder.

    python3 -I packaging/lomaputta.py FONTS_DIR KHIANKRUB_SRC

Lomaputta is by wd of thaitux.info (https://www.thaitux.info/node/582), a hinted version of TLWG's
Loma (Sirichai Lerdvorawut, (c) NECTEC 2003), under the GNU GPL 2 or later with the font exception.
The release is pinned by KhianKrub's `packaging/web/lomaputta-fonts.json` (archive and face
checksums). Written into FONTS_DIR, unmodified: Lomaputta.ttf, Lomaputta-Bold.ttf, the licence from
the fonts' name tables (LICENSE-Lomaputta.txt), the GPL text (LICENSE-GPL-2.0.txt) and the
corresponding source (Lomaputta-src-20100602.tar.gz), as the GPL asks.

The files are taken from the first place that has them with the right checksums: KhianKrub's web
font folder (`dist/web/fonts`, `target/web-fonts`), the archive cache (`target/sipa-fonts/lomaputta`,
as `packaging/web/prepare-fonts.py` leaves it), the publisher, then khiankrub.app, which serves the
same files.
"""
import hashlib
import io
import json
import shutil
import struct
import sys
import tarfile
import urllib.request
from pathlib import Path

MIRROR = "https://khiankrub.app/fonts/"


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "KrubOffice-build"})
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def names(data):
    """The font's name table strings (Windows/Unicode records, first of each id)."""
    for i in range(struct.unpack_from(">H", data, 4)[0]):
        tag, _, offset, _ = struct.unpack_from(">4sIII", data, 12 + 16 * i)
        if tag != b"name":
            continue
        _, count, strings = struct.unpack_from(">HHH", data, offset)
        out = {}
        for j in range(count):
            platform, _, _, key, length, start = struct.unpack_from(">HHHHHH", data, offset + 6 + 12 * j)
            if platform in (0, 3):
                out.setdefault(key, data[offset + strings + start:offset + strings + start + length].decode("utf-16-be"))
        return out
    raise ValueError("font has no name table")


def archive(item, cache, local_dirs):
    """The pinned archive `item` (binary or source), checked against its checksum."""
    for d in [cache, *local_dirs]:
        p = d / item["archive"]
        if p.is_file() and sha(p.read_bytes()) == item["sha256"]:
            return p.read_bytes()
    errors = []
    for url in [item["url"], MIRROR + item["archive"]]:
        try:
            data = fetch(url)
        except OSError as e:
            errors.append(f"{url}: {e}")
            continue
        if sha(data) == item["sha256"]:
            cache.mkdir(parents=True, exist_ok=True)
            (cache / item["archive"]).write_bytes(data)
            return data
        errors.append(f"{url}: checksum mismatch")
    raise ValueError(f"cannot get {item['archive']}: " + "; ".join(errors))


def faces(package, cache, local_dirs):
    """(file, bytes) of each pinned face: loose files already checked, else from the binary archive."""
    out = []
    wanted = {f["file"]: f for f in package["faces"]}
    for d in local_dirs:
        found = [(f, (d / f).read_bytes()) for f in wanted if (d / f).is_file()]
        if len(found) == len(wanted) and all(sha(b) == wanted[f]["sha256"] for f, b in found):
            return found
    try:
        data = archive(package["binary"], cache, local_dirs)
        with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
            for face in package["faces"]:
                stream = tar.extractfile(face["source"])
                if stream is None:
                    raise ValueError("missing " + face["source"])
                out.append((face["file"], stream.read()))
    except (OSError, ValueError, tarfile.TarError):
        # The publisher refused: the same faces, loose, from the site.
        out = [(f, fetch(MIRROR + f)) for f in wanted]
    for f, b in out:
        if sha(b) != wanted[f]["sha256"]:
            raise ValueError("unexpected font file: " + f)
    return out


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    dest, src = Path(sys.argv[1]), Path(sys.argv[2])
    package = json.loads((src / "packaging/web/lomaputta-fonts.json").read_text())
    cache = src / "target/sipa-fonts/lomaputta"
    local_dirs = [src / "dist/web/fonts", src / "target/web-fonts"]
    dest.mkdir(parents=True, exist_ok=True)
    licence = ""
    for f, data in faces(package, cache, local_dirs):
        n = names(data)
        if "General Public License" not in n.get(13, ""):
            raise ValueError("no GPL licence in " + f)
        licence = licence or n.get(0, "") + "\n\n" + n[13] + "\n"
        (dest / f).write_bytes(data)
    licence += (
        "\nLomaputta (โลมาบุตร) by wd, thaitux.info (" + package["release"] + "), a hinted version of Loma.\n"
        "The full GPL text is in LICENSE-GPL-2.0.txt; the font's source is " + package["source"]["archive"] + ",\n"
        "next to this file, and at " + package["source"]["url"] + "\n"
    )
    (dest / package["license_file"]).write_text(licence, encoding="utf-8")
    (dest / package["source"]["archive"]).write_bytes(archive(package["source"], cache, local_dirs))
    shutil.copyfile(Path(__file__).with_name("fonts") / "LICENSE-GPL-2.0.txt", dest / "LICENSE-GPL-2.0.txt")
    print("Lomaputta: " + ", ".join(sorted(p.name for p in dest.glob("Lomaputta*"))))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, struct.error, tarfile.TarError) as e:
        sys.exit("Lomaputta: " + str(e))
