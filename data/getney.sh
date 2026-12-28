cd "$(dirname "$0")/ney"
f(){ curl -sfL --retry 5 -C - -o $1.part https://huggingface.co/datasets/shekar-ai/Neyshekar/resolve/main/data/$1 && mv $1.part $1 && echo ok $1; }
export -f f
printf '%s\n' validation-0000{0,2}-of-00004.parquet test-0000{0,2}-of-00004.parquet train-000{00,04,08,12,16,20}-of-00022.parquet | xargs -P 3 -I{} bash -c 'f {}'
