#!/bin/sh
set -eu

release_key='@RELEASE_KEY@'
release_name=agent-platform-release
program=agent-platform
checksums=SHA256SUMS
signature=$checksums.sig
here=$(cd "$(dirname "$0")" && pwd)
target=$HOME/.local/bin
language=$(printf '%s' "${AGENT_LANG:-${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}}" | tr 'A-Z_' 'a-z-')

say() {
    case $language in
        zh-tw* | zh-hant* | zh-hk* | zh-mo*) printf '%s\n' "$1" ;;
        *) printf '%s\n' "$2" ;;
    esac
}

refuse() {
    say "沒有安裝：$1" "Not installed: $2" >&2
    exit 1
}

cannot_write() {
    refuse "不能寫入 $target。檢查這個資料夾的權限與磁碟空間，再重新安裝。" \
        "cannot write to $target. Check its permissions and the free disk space, then install again."
}

if [ "$(uname -s) $(uname -m)" != "Linux x86_64" ]; then
    refuse "這份程式只能在 Linux x86_64 電腦執行，這台是 $(uname -s) $(uname -m)。" \
        "this program needs Linux x86_64, but this computer is $(uname -s) $(uname -m)."
fi
if ! command -v ssh-keygen > /dev/null; then
    refuse "缺少核對簽章的工具 ssh-keygen。先執行 sudo apt install openssh-client，再重新安裝。" \
        "ssh-keygen, which checks the signature, is missing. Run sudo apt install openssh-client, then install again."
fi
for file in $program $checksums $signature; do
    if [ ! -f "$here/$file" ]; then
        refuse "缺少 $file。把全部檔案重新下載到同一個資料夾，再重新安裝。" \
            "$file is missing. Download all the files into one folder again, then install again."
    fi
done

mkdir -p "$target" || cannot_write
work=$(mktemp -d "$target/.$program.XXXXXX") || cannot_write
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
cp "$here/$program" "$here/$checksums" "$here/$signature" "$work" || cannot_write
cd "$work"

printf 'release %s\n' "$release_key" > signers || cannot_write
if ! ssh-keygen -Y verify -f signers -I release -n $release_name -s $signature < $checksums > /dev/null 2>&1; then
    refuse "簽章不對。檔案不是我們發布的，或下載沒有完成。從原來的來源重新下載。" \
        "the signature is wrong. We did not publish these files, or the download is not complete. Download them again from the original source."
fi
if [ "$(sha256sum $program)" != "$(cat $checksums)" ]; then
    refuse "校驗碼不對。$program 下載沒有完成，或內容被改過。重新下載。" \
        "the checksum is wrong. The download of $program is not complete, or its content was changed. Download it again."
fi
chmod 755 $program
if ! ./$program version > /dev/null; then
    refuse "程式不能在這台電腦執行。需要 Ubuntu 24.04 或更新的版本。" \
        "the program cannot run on this computer. It needs Ubuntu 24.04 or later."
fi
mv -fT $program "$target/$program" || cannot_write

say "已安裝到 $target/$program。下一步，檢查這台電腦：" \
    "Installed to $target/$program. Next, check this computer:"
printf '%s\n' "$target/$program doctor"
