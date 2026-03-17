# Mini-Deduplicator
This is a quick cli utility I threw together because I was mildly annoyed I didn't have a better way to do this.
Use:
```sh
# Reads every file in chosen directories and any number of chosen files, compares hashes, and outputs a list of duplicates and uniques (human readable)
mini-deduplicator any/number of/different/directories in/any/place or/files.of any.type
```
mini-deduplicator also accepts two env variables for scripting: OUTPUT_TYPE and MAX_FDS.
- MAX_FDS will change the amount of concurrent files that can be opened at once.
  - MAX_FDS is 255 by default (or if env fails to parse), but your os can *probably* do up to 1024 without an issue, and this program will attempt to run with up to 2^64-1 file descriptors (on a 64 bit os) at once if you ask it to.
  - I do not recommend opening 18 quintillion files at once.
- OUTPUT_TYPE changes the format of stdout for piping

```sh
# Exactly the same as no env
OUTPUT_TYPE=VISUAL mini-deduplicator whatever/dir

# Outputs a line separated list of the filenames of the first encounters with each file
OUTPUT_TYPE=UNIQUE mini-deduplicator whatever/dir

# Outputs a line separated list of all non-unique filenames, skipping the first instance of each file
OUTPUT_TYPE=DUPLICATES mini-deduplicator whatever/dir
```

Here's the script I wrote this tool for, also:

`deduplicate_all.fish`
```fish
#!/usr/bin/fish
for dir in *
  echo "Deduplicating files in $dir";
  cd $dir;
  mkdir -p duplicates;
  OUTPUT_TYPE=DUPLICATES mini-deduplicator . | xargs -I{} mv {} duplicates;
  cd ..;
end
```
