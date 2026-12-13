"""Extract dependency notices from the exact locally resolved Cargo packages."""
import pathlib, subprocess, re, os, sys
roots = list((pathlib.Path(os.getenv("CARGO_HOME",pathlib.Path.home()/".cargo"))/"registry"/"src").glob("*"))
tree = subprocess.check_output(["cargo","tree","--locked","--edges","normal","--prefix","none","--format","{p}"],text=True)
names = sorted(set(re.findall(r"^([\w-]+) v([^\s]+)",tree,re.M)))
with open(sys.argv[1],"w",encoding="utf-8") as out:
    for name,version in names:
        if name=="rill":continue
        base=next(d/f"{name}-{version}" for d in roots if (d/f"{name}-{version}").is_dir())
        print(f"\n--- {name} {version} ---\nhttps://crates.io/crates/{name}/{version}",file=out)
        for f in sorted(base.iterdir()):
            if f.is_file() and f.name.lower().startswith(("license","copyright","copying","notice","licence")):
                print(f.read_text(encoding="utf-8",errors="replace"),file=out)
