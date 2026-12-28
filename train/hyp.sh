# hyp.sh MODEL SPLIT SUFFIX THREADS : decode every packed clip of a split
cd "$(dirname "$0")/.."; for j in data/ney/$2/*.json; do case $j in *.lab.json) continue;; esac; b=${j%.json}; [ -s $b.$3 ] && continue
python3 -I -c "import json,sys;[print(m['id'],m['o'],m['n'],sep='\t') for m in json.load(open(sys.argv[1]))]" $j > $b.tsv
$TMPDIR/target-bench2/release/pack $1 models/silero_vad.onnx 4 $b.i16 $b.tsv $4 > $b.$3.tmp && mv $b.$3.tmp $b.$3; done
