import {appendFileSync, readFileSync} from "node:fs"
const [name,file]=process.argv.slice(2)
const records=readFileSync(file,"utf8").split(/\r?\n/)
function total(prefix){
 return records.filter(s=>s.startsWith(prefix)).reduce((n,s)=>n+Number(s.slice(prefix.length)),0)
}
const found=total("LF:"),hit=total("LH:")
const line="### "+name+" coverage\n\n"+hit+" / "+found+" lines ("+(found?(hit*100/found).toFixed(2):"n/a")+"%)\n"
if(process.env.GITHUB_STEP_SUMMARY)appendFileSync(process.env.GITHUB_STEP_SUMMARY,line)
console.log(line)
