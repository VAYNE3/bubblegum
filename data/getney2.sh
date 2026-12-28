cd "$(dirname "$0")/ney"
g(){ for k in $(seq 40); do curl -sfL --retry 3 -C - -o $1 https://huggingface.co/datasets/shekar-ai/Neyshekar/resolve/main/data/${1%.part}; [ "$(tail -c4 $1)" = PAR1 ] && mv $1 ${1%.part} && echo ok ${1%.part} && return; sleep 2; done; echo FAIL $1; }
export -f g; printf '%s\n' train-000{00,04,08,12}-of-00022.parquet.part | xargs -P 2 -I{} bash -c 'g {}'
