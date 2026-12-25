"""Independent CLI acceptance suite for a reviewed ViLok 0.3 build.
No model output execution, no changes to project; only supplied trusted executable."""
import argparse, pathlib, subprocess, tempfile, json, sys
CASES=[]
def ok(group,name,source,output,stdin=""):
    CASES.append(dict(group=group,name=name,source=source,stdin=stdin,stage="run",output=output))
def err(group,name,source,stage="check",hint=None):
    CASES.append(dict(group=group,name=name,source=source,stdin="",stage=stage,hint=hint))
g="names-notes"
ok(g,"snake case","set item_price to 12\nshow item_price","12\n")
ok(g,"single letter","set a to 8\nshow a","8\n")
ok(g,"note text skipped",'note a "broken quote\nshow "ok"',"ok\n")
ok(g,"note alone","note\nshow 1","1\n")
ok(g,"nested notes","repeat 2 times\nnote this is skipped\nshow 3\nend repeat","3\n3\n")
ok(g,"literal note preserved",'show "note the date"',"note the date\n")
for n in ["Price","_price","price_","unit__price","price2","set","show","note","with","and","or","times","for"]:
    err(g,"invalid name "+n,"set "+n+" to 1")
err(g,"inline note","show 1 note")
err(g,"note line numbering","note ignored\nshow missing",hint="Line 2")
g="integer-maths"
ok(g,"signed literal","show -3","-3\n")
ok(g,"subtract","show 10 - 3","7\n")
ok(g,"multiply negative","show 2 * -3","-6\n")
ok(g,"sum chain","show 1 + 2 + 3","6\n")
ok(g,"subtract chain","show 10 - 3 - 2","5\n")
ok(g,"multiply chain","show 2 * 3 * 4","24\n")
ok(g,"nested brackets","show 1 + (2 * (3 + 1))","9\n")
ok(g,"grouped subtraction","show 10 - (3 - 2)","9\n")
ok(g,"signed minimum","show -9223372036854775808","-9223372036854775808\n")
ok(g,"signed input","ask for a number as n\nshow n","n: -4\n","-4\n")
ok(g,"checked max","show 9223372036854775807","9223372036854775807\n")
err(g,"mixed operators","show 1 + 2 * 3",hint="bracket")
err(g,"empty group","show ()")
err(g,"missing close","show (1 + 2")
err(g,"missing open","show 1 + 2)")
err(g,"spaced minus literal","show - 3")
err(g,"too large literal","show 9223372036854775808")
err(g,"positive overflow","show 9223372036854775807 + 1",stage="run",hint="too large")
err(g,"negative overflow","show -9223372036854775808 - 1",stage="run",hint="too small")
err(g,"mul overflow","show 9223372036854775807 * 2",stage="run",hint="too large")
err(g,"depth limit","show "+"("*33+"1"+")"*33)
err(g,"division postponed","show 7 / 2")
g="text-joining"
ok(g,"join number",'show "Total:" with 25',"Total: 25\n")
ok(g,"join text",'show "a" with "b"',"a b\n")
ok(g,"join chain",'show "a" with "b" with 3',"a b 3\n")
ok(g,"join assignment",'set label to "Total:" with 25\nshow label',"Total: 25\n")
ok(g,"literal with",'show "go with me"',"go with me\n")
err(g,"missing right",'show "a" with')
err(g,"mixed operators",'show "a" with 1 + 2',hint="bracket")
err(g,"type preserved",'set number to 1\nset number to "A" with 5')
g="comparisons"
for name,condition,expected in [
 ("not equal","2 is not 3","yes"),("equal false","2 is not 2","no"),
 ("greater","3 is more than 2","yes"),("greater edge","2 is more than 2","no"),
 ("less","2 is less than 3","yes"),("less edge","2 is less than 2","no"),
 ("at least edge","3 is at least 3","yes"),("at most edge","3 is at most 3","yes"),
 ("text not equal",'"a" is not "b"',"yes"),("true and true","1 is 1 and 2 is 2","yes"),
 ("false and true","1 is 2 and 2 is 2","no"),("false or true","1 is 2 or 2 is 2","yes"),
 ("false or false","1 is 2 or 2 is 3","no"),("three and","1 is 1 and 2 is 2 and 3 is 3","yes")]:
    ok(g,name,"if "+condition+'\nshow "yes"\notherwise\nshow "no"\nend if',expected+"\n")
for name,condition in [("ordering text",'"a" is more than "b"'),("type mismatch",'1 is not "1"'),("half check","1 is 1 or 2"),("mixed join","1 is 1 and 2 is 2 or 3 is 3"),("operator symbol","1 > 0")]:
    err(g,name,"if "+condition+"\nshow 1\nend if")
ok(g,"both paths define","if 1 is at least 1\nset result to 7\notherwise\nset result to 8\nend if\nshow result","7\n")
err(g,"only one path defines","if 1 is at least 1\nset result to 7\nend if\nshow result")
def main():
    ap=argparse.ArgumentParser();ap.add_argument("--binary",required=True);ap.add_argument("--group",choices=sorted({c["group"] for c in CASES}));ap.add_argument("--output",default="acceptance-results.json");args=ap.parse_args()
    binary=pathlib.Path(args.binary).resolve(); assert binary.is_file()
    results=[]
    with tempfile.TemporaryDirectory(prefix="vilok-acceptance-") as td:
        temp=pathlib.Path(td)/"case.vilok"
        for c in CASES:
            if args.group and c["group"]!=args.group: continue
            temp.write_text(c["source"],encoding="utf-8")
            stage=c["stage"]
            check=subprocess.run([str(binary),"check",str(temp)],input="",text=True,encoding="utf-8",errors="replace",capture_output=True,timeout=5)
            want_success="output" in c
            if stage=="check":
                passed=check.returncode!=0 and (not c.get("hint") or c["hint"].lower() in check.stderr.lower())
                exe=check
            elif check.returncode!=0:
                passed=False; exe=check
            else:
                exe=subprocess.run([str(binary),"run",str(temp)],input=c.get("stdin",""),text=True,encoding="utf-8",errors="replace",capture_output=True,timeout=5)
                if want_success: passed=exe.returncode==0 and exe.stdout==c["output"]
                else: passed=exe.returncode!=0 and (not c.get("hint") or c["hint"].lower() in exe.stderr.lower())
            results.append(dict(group=c["group"],name=c["name"],passed=passed,exit=exe.returncode,stdout=exe.stdout,stderr=exe.stderr))
    summary={g:{"passed":sum(r["passed"] for r in results if r["group"]==g),"total":sum(r["group"]==g for r in results)} for g in sorted({r["group"] for r in results})}
    pathlib.Path(args.output).write_text(json.dumps({"summary":summary,"cases":results},indent=2),encoding="utf-8")
    print(json.dumps(summary,indent=2)); return 0 if all(r["passed"] for r in results) else 1
if __name__=="__main__":sys.exit(main())
