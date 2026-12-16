//! The setup's page as the phone or the computer shows it: one page, everything it needs in it,
//! so it works on a Wi-Fi with no internet.
//!
//! Files picked or dropped are sent one after another in pieces, each piece's answer saying where
//! the file has got to: a dropped Wi-Fi is waited out and the file goes on from where the
//! handheld has it, never from the start. The page says how long what is left should take, at
//! the speed it has seen, and past 2 GB that a card reader is quicker. Under the files are the
//! sign-ins and Game Hint's AI key, unless the Wi-Fi is open, and the "I'm done" button, which
//! moves the handheld on.

use crate::hint_ai::Provider;
use crate::hint_phone::{escaped, STYLE};

/// What the page offers.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The sign-ins and the AI key: not on an open Wi-Fi.
    pub sign_ins: bool,
    /// ScreenScraper's sign-in: only on a build with its key.
    pub scraper: bool,
}

/// The page.
pub fn page(shown: &Shown) -> String {
    let accounts = match shown.sign_ins {
        true => accounts(shown.scraper),
        false => OPEN_WIFI.to_string(),
    };
    [
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Proto-Zero setup</title><style>",
        STYLE,
        PAGE_STYLE,
        "</style></head><body><h1>Proto-Zero setup</h1>\
         <p class=\"system\">Send games, BIOS files and keys to the handheld over this Wi-Fi.</p>",
        FILES,
        &accounts,
        DONE,
        "<script>",
        SCRIPT,
        "</script></body></html>",
    ]
    .concat()
}

const FILES: &str = "<h2>Games and BIOS files</h2>\
<p class=\"note\">Game Boy, Game Boy Color, GBA and SNES games, PlayStation and PSP discs, \
<code>gba_bios.bin</code>, a PlayStation BIOS (<code>scph*.bin</code>) and a Switch's \
<code>prod.keys</code>. Each goes where it belongs. Unzip archives first.</p>\
<label class=\"drop\" id=\"drop\">Pick files, or drop them here\
<input type=\"file\" id=\"pick\" multiple></label>\
<p id=\"eta\" class=\"note\"></p>\
<p id=\"reader\" class=\"warn\" hidden>Over 2 GB to send: a card reader is much quicker. \
Put the card in a computer and copy games into Games, in their system's folder.</p>\
<p id=\"room\" class=\"note\"></p><div id=\"files\"></div>";

const OPEN_WIFI: &str = "<h2>Accounts</h2><p class=\"warn\">This Wi-Fi is open, so anyone near \
could read a password sent over it. Sign in to RetroAchievements and ScreenScraper, and type an \
AI key, on the handheld instead: Settings, then Set Up.</p>";

const DONE: &str = "<h2>Finished?</h2><button id=\"done\">I'm done</button>\
<p class=\"note\">The handheld goes on to its last step. Files still sending are stopped.</p>";

/// The sign-ins, each checked with its service before the handheld keeps it, and the AI key.
fn accounts(scraper: bool) -> String {
    let mut providers = String::new();
    for provider in Provider::ALL {
        providers.push_str("<option value=\"");
        providers.push_str(provider.key());
        providers.push_str("\">");
        providers.push_str(&escaped(provider.name()));
        providers.push_str(" (keys at ");
        providers.push_str(&escaped(provider.keys_at()));
        providers.push_str(")</option>");
    }
    let scraper = match scraper {
        true => sign_in(
            "scraper",
            "ScreenScraper",
            "For cart labels: the scans of each game's own label.",
        ),
        false => String::new(),
    };
    [
        "<h2>Accounts</h2>",
        &sign_in(
            "cheevos",
            "RetroAchievements",
            "For achievements, and the name friends see. Only the site's token is kept.",
        ),
        &scraper,
        "<form id=\"aikey\"><h3>Game Hint's AI</h3><p class=\"note\">Your own API key, for \
         the in-game menu's Game Hint.</p><label>Service<select name=\"provider\">",
        &providers,
        "</select></label><label>Key<input name=\"key\" autocomplete=\"off\" \
         autocapitalize=\"off\" spellcheck=\"false\"></label><label>Model, blank for its \
         default<input name=\"model\" autocomplete=\"off\" autocapitalize=\"off\" \
         spellcheck=\"false\"></label><button>Save on the handheld</button>\
         <p class=\"said\"></p></form>",
    ]
    .concat()
}

fn sign_in(id: &str, name: &str, what: &str) -> String {
    [
        "<form id=\"",
        id,
        "\"><h3>",
        name,
        "</h3><p class=\"note\">",
        what,
        "</p><label>User name<input name=\"user\" autocomplete=\"username\" \
         autocapitalize=\"off\" spellcheck=\"false\"></label><label>Password<input \
         name=\"password\" type=\"password\" autocomplete=\"current-password\"></label>\
         <button>Sign in</button><p class=\"said\"></p></form>",
    ]
    .concat()
}

const PAGE_STYLE: &str = "a{color:#8ab4ff}h2{font-size:1.1rem;margin:1.6rem 0 .3rem}\
h3{font-size:1rem;margin:1.2rem 0 .2rem}label{display:block;margin:.6rem 0;color:#aaa}\
input,select{display:block;box-sizing:border-box;width:100%;margin-top:.3rem;padding:.6rem;\
font:inherit;background:#222;color:#eee;border:1px solid #444;border-radius:.4rem}\
button{display:block;width:100%;margin:.4rem 0;padding:.8rem;font:inherit;font-weight:bold;\
border:0;border-radius:.4rem;background:#3b6ef5;color:#fff}button.quiet{background:#333}\
.drop{border:2px dashed #555;border-radius:.6rem;padding:1rem;text-align:center}\
.file{background:#1b1b1b;border-radius:.4rem;padding:.5rem .6rem;margin:.5rem 0}\
progress{width:100%}.note{color:#aaa;font-size:.9rem}.why{color:#ff8a80}.ok{color:#9be29b}\
.warn{color:#ffd27f}code{color:#ddd}";

/// Sends the files and the forms. Every file is asked about first (`begin`), then sent in
/// pieces of 8 MB (`put`); an answer of 409 says where the handheld's copy really ends.
const SCRIPT: &str = r#"var CHUNK=8388608,queue=[],busy=false,speed=0,stopped=false;
function $(id){return document.getElementById(id)}
function enc(s){return encodeURIComponent(s)}
function sleep(ms){return new Promise(function(r){setTimeout(r,ms)})}
function size(n){var u=['B','KB','MB','GB'],i=0;while(n>=1024&&i<3){n/=1024;i++}return (i?n.toFixed(1):n)+' '+u[i]}
function left(bytes){var s=bytes/(speed||3e6);return s<90?'under 2 minutes':'about '+Math.round(s/60)+' minutes'}
function say(q,text,cls){var st=q.el.querySelector('.st');st.textContent=text;st.className='st '+(cls||'')}
function estimate(){var total=0;queue.concat(busy&&window.current?[window.current]:[]).forEach(function(q){total+=q.f.size-(q.off||0)});
$('eta').textContent=total?size(total)+' to send: '+left(total)+(speed?' at this Wi-Fi\'s speed.':' at a usual Wi-Fi\'s speed.'):'';
$('reader').hidden=total<2147483648}
function add(files){for(var i=0;i<files.length;i++){var f=files[i],el=document.createElement('div');el.className='file';
el.innerHTML='<b></b><div class="st note">Waiting</div><progress max="1" value="0"></progress><div class="act"></div>';
el.querySelector('b').textContent=f.name;$('files').appendChild(el);queue.push({f:f,el:el,disc:'',replace:false})}estimate();run()}
function ask(q,question,choices){var act=q.el.querySelector('.act');act.textContent='';var p=document.createElement('p');p.textContent=question;act.appendChild(p);
choices.forEach(function(c){var b=document.createElement('button');b.className='quiet';b.textContent=c[0];
b.onclick=function(){act.textContent='';if(c[1]()!==false){queue.push(q);estimate();run()}};act.appendChild(b)})}
async function call(method,url,body){var r=await fetch(url,{method:method,body:body,credentials:'same-origin'});var j={};try{j=await r.json()}catch(e){}j.status=r.status;return j}
function query(q){return 'name='+enc(q.f.name)+'&size='+q.f.size+(q.disc?'&disc='+q.disc:'')+(q.replace?'&replace=1':'')}
async function begin(q){for(;;){if(stopped)return {};try{return await call('POST','begin?'+query(q))}catch(e){say(q,'Waiting for the handheld to answer','warn');await sleep(3000)}}}
async function run(){if(busy)return;busy=true;while(queue.length&&!stopped){var q=queue.shift();window.current=q;try{await send(q)}catch(e){say(q,'Stopped: '+e,'why')}}busy=false;window.current=null;estimate()}
async function send(q){var bar=q.el.querySelector('progress'),f=q.f,b=await begin(q);
if(b.state==='same'){q.off=f.size;bar.value=1;say(q,'Already on the card','ok');return}
if(b.state==='differs'){q.off=f.size;say(q,'Another file of this name is on the card ('+size(b.size)+').','warn');
ask(q,'Replace it?',[['Replace it',function(){q.replace=true;q.off=0}],['Keep the one on the card',function(){return false}]]);return}
if(b.state==='ask'){q.off=f.size;ask(q,'A PlayStation or a PSP game?',[['PlayStation',function(){q.disc='ps1';q.off=0}],['PSP',function(){q.disc='psp';q.off=0}]]);return}
if(b.state!=='ready'){q.off=f.size;say(q,b.why||'The handheld refused it','why');return}
var off=b.offset,from=off,t0=Date.now();say(q,'Sending to '+b.to);
do{if(stopped)return;var end=Math.min(off+CHUNK,f.size),r;
try{r=await call('PUT','put?'+query(q)+'&offset='+off,f.slice(off,end))}
catch(e){say(q,'The Wi-Fi dropped: going on once it is back','warn');await sleep(3000);var again=await begin(q);
if(again.state==='same'){bar.value=1;say(q,'On the card','ok');return}if(again.state!=='ready')return;off=from=again.offset;t0=Date.now();continue}
if(r.status===409||(r.status===400&&r.offset!==undefined)){off=r.offset;continue}
if(r.status>=300){q.off=f.size;say(q,r.why||'The handheld refused it','why');return}
off=r.offset;q.off=off;bar.value=off/f.size;var secs=(Date.now()-t0)/1000;if(secs>1)speed=(off-from)/secs;estimate();
if(r.done){bar.value=1;say(q,r.warn||'On the card, in '+b.to,r.warn?'warn':'ok');return}
say(q,size(off)+' of '+size(f.size)+', '+left(f.size-off)+' left')}while(off<f.size)}
$('pick').onchange=function(){add(this.files);this.value=''};
var drop=$('drop');drop.ondragover=function(e){e.preventDefault()};drop.ondrop=function(e){e.preventDefault();add(e.dataTransfer.files)};
function form(id,url){var el=$(id);if(!el)return;el.onsubmit=async function(e){e.preventDefault();var out=el.querySelector('.said');
out.textContent='Checking';out.className='said note';var data=new URLSearchParams(new FormData(el)),r;
try{r=await call('POST',url,data)}catch(x){out.textContent='The handheld did not answer';out.className='said why';return}
out.textContent=r.said||'Refused';out.className='said '+(r.ok?'ok':'why');var pw=el.querySelector('[type=password]');if(pw)pw.value=''}}
form('cheevos','cheevos');form('scraper','scraper');form('aikey','aikey');
async function look(){if(stopped)return;try{var s=await call('GET','status');$('room').textContent=s.free===null?'':size(s.free)+' free on the card.'}catch(e){}setTimeout(look,5000)}look();
$('done').onclick=async function(){if(busy&&!confirm('A file is still being sent. Stop it and finish?'))return;stopped=true;
try{await call('POST','done')}catch(e){}document.body.innerHTML='<h1>All set</h1><p>The handheld goes on from here. You can close this page.</p>'};"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hint_phone::tests::fits_a_phone;

    #[test]
    fn the_page_fits_a_phone_open_wifi_or_not() {
        for sign_ins in [true, false] {
            for scraper in [true, false] {
                fits_a_phone(&page(&Shown { sign_ins, scraper }));
            }
        }
    }

    #[test]
    fn sign_ins_show_only_where_they_are_safe_and_offered() {
        let all = page(&Shown {
            sign_ins: true,
            scraper: true,
        });
        for form in [
            "id=\"cheevos\"",
            "id=\"scraper\"",
            "id=\"aikey\"",
            "id=\"done\"",
        ] {
            assert!(all.contains(form), "{form}");
        }
        let keyless = page(&Shown {
            sign_ins: true,
            scraper: false,
        });
        assert!(!keyless.contains("id=\"scraper\""));
        let open = page(&Shown {
            sign_ins: false,
            scraper: true,
        });
        for form in ["id=\"cheevos\"", "id=\"scraper\"", "id=\"aikey\""] {
            assert!(!open.contains(form), "{form} on an open Wi-Fi");
        }
        assert!(open.contains("on the handheld instead"));
        assert!(open.contains("id=\"done\""));
    }

    #[test]
    fn the_page_needs_nothing_from_the_internet() {
        let html = page(&Shown {
            sign_ins: true,
            scraper: true,
        });
        for outside in ["src=\"http", "href=\"http", "<link", "@import", "src=\"//"] {
            assert!(!html.contains(outside), "{outside}");
        }
        assert!(html.contains("Proto-Zero"));
        assert!(!html.to_lowercase().contains("omega"));
    }
}
