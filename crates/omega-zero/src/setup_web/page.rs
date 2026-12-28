//! The setup's page as the phone or the computer shows it: one page, everything it needs in it,
//! so it works on a Wi-Fi with no internet.
//!
//! It is laid out in steps, one open at a time: games, the BIOS files, a Switch's `prod.keys`,
//! then the sign-ins and Game Hint's AI key, unless the Wi-Fi is open. Each step has its own
//! place for what it asks for and its own Skip, which goes on to the next; the "I'm done" button
//! under them moves the handheld on.
//!
//! Files picked or dropped are sent one after another in pieces, whichever step is open, each
//! piece's answer saying where the file has got to: a dropped Wi-Fi is waited out and the file
//! goes on from where the handheld has it, never from the start. The page says how long what is
//! left should take, at the speed it has seen, and past 2 GB that a card reader is quicker.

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
    let mut steps = vec![
        ("Games", GAMES.to_string()),
        ("BIOS files", BIOS.to_string()),
        ("Switch keys", KEYS.to_string()),
    ];
    match shown.sign_ins {
        true => steps.extend(accounts(shown.scraper)),
        false => steps.push(("Accounts", OPEN_WIFI.to_string())),
    }
    let steps: String = steps
        .iter()
        .enumerate()
        .map(|(i, (name, body))| step(i + 1, name, body))
        .collect();
    [
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>Proto-Zero setup</title><style>",
        STYLE,
        PAGE_STYLE,
        "</style></head><body><h1><span class=\"proto\">PROTO</span>-<span \
         class=\"zero\">ZERO</span> setup</h1>\
         <p class=\"system\">Every step can be skipped, and opened again with a tap.</p>",
        &steps,
        DONE,
        "<script>",
        SCRIPT,
        "</script></body></html>",
    ]
    .concat()
}

/// A step, the first one open: its number and name, how it stands, what it asks for and its Skip.
fn step(number: usize, name: &str, body: &str) -> String {
    let open = if number == 1 { " open" } else { "" };
    format!(
        "<details class=\"step\"{open}><summary><b class=\"num\">{number}</b><span>{name}</span>\
         <span class=\"how\"></span></summary>{body}<button type=\"button\" \
         class=\"quiet next\">Skip</button></details>"
    )
}

const GAMES: &str = "<p class=\"note\">Game Boy, Game Boy Color, GBA and SNES games, PlayStation \
and PSP discs. Each goes to its system's folder. Unzip archives first.</p>\
<label class=\"drop\">Pick games, or drop them here<input type=\"file\" multiple></label>\
<p id=\"reader\" class=\"warn\" hidden>Over 2 GB to send: a card reader is much quicker. \
Put the card in a computer and copy games into Games, in their system's folder.</p>\
<div class=\"files\"></div>";

/// A place for one file says what it is kept as (`data-as`), whatever it was called.
const BIOS: &str = "<p class=\"note\">From your own consoles.</p>\
<label class=\"drop\" data-as=\"gba_bios.bin\">Game Boy Advance BIOS, 16 KB\
<input type=\"file\"></label>\
<label class=\"drop\" data-ps1>PlayStation BIOS, 512 KB, named as its model: \
<code>scph5501.bin</code><input type=\"file\" multiple></label><div class=\"files\"></div>";

const KEYS: &str = "<p class=\"note\">For Switch Local, which trades and battles with a \
Switch.</p><label class=\"drop\" data-as=\"prod.keys\">Your Switch's <code>prod.keys</code>\
<input type=\"file\"></label><div class=\"files\"></div>";

const OPEN_WIFI: &str = "<p class=\"warn\">This Wi-Fi is open, so anyone near \
could read a password sent over it. Sign in to RetroAchievements and ScreenScraper, and type an \
AI key, on the handheld instead: Settings, then Set Up.</p>";

const DONE: &str = "<p id=\"eta\" class=\"note\"></p><p id=\"room\" class=\"note\"></p>\
<button id=\"done\">I'm done</button>\
<p class=\"note\">The handheld goes on to its last step. Files still sending are stopped.</p>";

/// The sign-ins, each checked with its service before the handheld keeps it, and the AI key.
fn accounts(scraper: bool) -> Vec<(&'static str, String)> {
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
    let mut steps = vec![(
        "RetroAchievements",
        sign_in(
            "cheevos",
            "For achievements, and the name friends see. Only the site's token is kept.",
        ),
    )];
    if scraper {
        steps.push((
            "ScreenScraper",
            sign_in(
                "scraper",
                "For cart labels: the scans of each game's own label.",
            ),
        ));
    }
    steps.push((
        "Game Hint's AI",
        [
            "<form id=\"aikey\"><p class=\"note\">Your own API key, for \
             the in-game menu's Game Hint.</p><label>Service<select name=\"provider\">",
            &providers,
            "</select></label><label>Key<input name=\"key\" autocomplete=\"off\" \
             autocapitalize=\"off\" spellcheck=\"false\"></label><label>Model, blank for its \
             default<input name=\"model\" autocomplete=\"off\" autocapitalize=\"off\" \
             spellcheck=\"false\"></label><button>Save on the handheld</button>\
             <p class=\"said\" role=\"status\"></p></form>",
        ]
        .concat(),
    ));
    steps
}

fn sign_in(id: &str, what: &str) -> String {
    [
        "<form id=\"",
        id,
        "\"><p class=\"note\">",
        what,
        "</p><label>User name<input name=\"user\" autocomplete=\"username\" \
         autocapitalize=\"off\" spellcheck=\"false\"></label><label>Password<input \
         name=\"password\" type=\"password\" autocomplete=\"current-password\"></label>\
         <button>Sign in</button><p class=\"said\" role=\"status\"></p></form>",
    ]
    .concat()
}

const PAGE_STYLE: &str = "h1{letter-spacing:.02em}.proto{color:#5aa2ff}.zero{color:#ff7a3c}\
label{display:block;margin:.6rem 0;color:#aaa}\
input,select{display:block;box-sizing:border-box;width:100%;margin-top:.3rem;padding:.6rem;\
font:inherit;background:#222;color:#eee;border:1px solid #444;border-radius:.4rem}\
button{display:block;width:100%;margin:.6rem 0;padding:.8rem;font:inherit;font-weight:bold;\
border:0;border-radius:.4rem;background:#2f62e0;color:#fff;cursor:pointer}\
button.quiet{background:#333}:focus-visible{outline:2px solid #ff7a3c;outline-offset:2px}\
.step{margin:.6rem 0;padding:0 .9rem;background:#1a1a1d;border:1px solid #2c2c31;\
border-radius:.7rem}.step[open]{border-color:#5aa2ff}\
summary{display:grid;grid-template-columns:1.9rem 1fr auto;gap:.7rem;align-items:center;\
padding:.8rem 0;font-weight:bold;cursor:pointer;list-style:none}\
summary::-webkit-details-marker{display:none}\
.num{line-height:1.9rem;text-align:center;border-radius:50%;background:#333}\
.step[open] .num{background:#2f62e0}.step.good .num{background:#2e7d4f}\
.how{color:#aaa;font-size:.9rem;font-weight:normal}\
.drop{border:2px dashed #555;border-radius:.6rem;padding:1rem;text-align:center;color:#ddd}\
.drop.over{border-color:#ff7a3c}\
.file{background:#232327;border-radius:.4rem;padding:.5rem .6rem;margin:.5rem 0}\
progress{width:100%}.note{color:#aaa;font-size:.9rem}.why{color:#ff8a80}.ok{color:#9be29b}\
.warn{color:#ffd27f}code{color:#fff}";

/// Sends the files and the forms. Every file is asked about first (`begin`), then sent in
/// pieces of 8 MB (`put`); an answer of 409 says where the handheld's copy really ends, and one
/// of 503 that it is busy, to be asked again.
const SCRIPT: &str = r#"var CHUNK=8388608,queue=[],busy=false,current=null,speed=0,stopped=false;
function $(id){return document.getElementById(id)}
function all(s){return [].slice.call(document.querySelectorAll(s))}
function enc(s){return encodeURIComponent(s)}
function sleep(ms){return new Promise(function(r){setTimeout(r,ms)})}
function size(n){var u=['B','KB','MB','GB'],i=0;while(n>=1024&&i<3){n/=1024;i++}return (i?n.toFixed(1):n)+' '+u[i]}
function left(bytes){var s=bytes/(speed||3e6);return s<90?'under 2 minutes':'about '+Math.round(s/60)+' minutes'}
var steps=all('.step');
function open(at){steps.forEach(function(s,i){s.open=i===at});var to=steps[at]||$('done');to.scrollIntoView({block:'nearest'});(steps[at]?to.querySelector('summary'):to).focus({preventScroll:true})}
function how(step,text,good){step.querySelector('.how').textContent=text;step.classList.toggle('good',!!good);step.querySelector('.next').textContent=text&&text!=='Skipped'?'Next':'Skip'}
steps.forEach(function(s,i){s.querySelector('.next').onclick=function(){if(!s.querySelector('.how').textContent)how(s,'Skipped');open(i+1)}});
function tally(step){var rows=[].slice.call(step.querySelectorAll('.file')),n=rows.filter(function(r){return r.dataset.on}).length;how(step,n+' of '+rows.length+' on the card',n===rows.length)}
function say(q,text,cls){var st=q.el.querySelector('.st');st.textContent=text;st.className='st '+(cls||'')}
function landed(q,text,cls){q.off=q.f.size;q.el.querySelector('progress').value=1;q.el.dataset.on=1;say(q,text,cls);tally(q.step)}
function refused(q,why){q.off=q.f.size;say(q,why||'The handheld refused it','why')}
function estimate(){var total=0;queue.concat(current?[current]:[]).forEach(function(q){total+=q.f.size-(q.off||0)});
$('eta').textContent=total?size(total)+' to send: '+left(total)+(speed?' at the speed so far.':' at a usual Wi-Fi speed.'):'';
$('reader').hidden=total<2147483648}
function add(place,files){var step=place.closest('.step');[].slice.call(files).forEach(function(f){var el=document.createElement('div');el.className='file';
el.innerHTML='<b></b><div class="st note">Waiting</div><progress max="1" value="0"></progress><div class="act"></div>';
el.querySelector('b').textContent=f.name;step.querySelector('.files').appendChild(el);
var q={f:f,name:place.dataset.as||f.name,el:el,step:step,disc:'',replace:false};
if('ps1' in place.dataset&&!/^scph.*\.bin$/i.test(f.name))refused(q,'Name it as its model first, as scph5501.bin');else queue.push(q)});tally(step);estimate();run()}
function ask(q,question,choices){var act=q.el.querySelector('.act');act.textContent='';var p=document.createElement('p');p.textContent=question;act.appendChild(p);
choices.forEach(function(c){var b=document.createElement('button');b.className='quiet';b.textContent=c[0];
b.onclick=function(){act.textContent='';if(c[1]()!==false){queue.push(q);estimate();run()}};act.appendChild(b)})}
async function call(method,url,body){for(;;){var r=await fetch(url,{method:method,body:body,credentials:'same-origin'});if(r.status===503){await sleep(1000);continue}
var j={};try{j=await r.json()}catch(e){}j.status=r.status;return j}}
function query(q){return 'name='+enc(q.name)+'&size='+q.f.size+(q.disc?'&disc='+q.disc:'')+(q.replace?'&replace=1':'')}
async function begin(q){for(;;){if(stopped)return {};try{return await call('POST','begin?'+query(q))}catch(e){say(q,'Waiting for the handheld to answer','warn');await sleep(3000)}}}
async function run(){if(busy)return;busy=true;while(queue.length&&!stopped){current=queue.shift();try{await send(current)}catch(e){refused(current,'Stopped: '+e)}}busy=false;current=null;estimate()}
async function send(q){var bar=q.el.querySelector('progress'),f=q.f,b=await begin(q);if(stopped)return;
if(b.state==='same')return landed(q,'Already on the card','ok');
if(b.state==='differs'){q.off=f.size;say(q,'Another file of this name is on the card ('+size(b.size)+').','warn');
return ask(q,'Replace it?',[['Replace it',function(){q.replace=true;q.off=0}],['Keep the one on the card',function(){landed(q,'Kept the one on the card','ok');return false}]])}
if(b.state==='ask'){q.off=f.size;say(q,'');return ask(q,'A PlayStation or a PSP game?',[['PlayStation',function(){q.disc='ps1';q.off=0}],['PSP',function(){q.disc='psp';q.off=0}]])}
if(b.state!=='ready')return refused(q,b.why);
var off=b.offset,from=off,t0=Date.now();function jump(to){off=from=to;t0=Date.now()}say(q,'Sending to '+b.to);
for(;;){if(stopped)return;var r;
try{r=await call('PUT','put?'+query(q)+'&offset='+off,f.slice(off,Math.min(off+CHUNK,f.size)))}
catch(e){say(q,'The Wi-Fi dropped: going on once it is back','warn');await sleep(3000);var again=await begin(q);if(stopped)return;
if(again.state==='same')return landed(q,'On the card','ok');if(again.state!=='ready')return refused(q,again.why);jump(again.offset);continue}
if(r.status===409||(r.status===400&&r.offset!==undefined)){if(r.offset===off)await sleep(1000);jump(r.offset);continue}
if(r.status>=300)return refused(q,r.why);
off=r.offset;q.off=off;bar.value=off/f.size;var secs=(Date.now()-t0)/1000;if(secs>1)speed=(off-from)/secs;estimate();
if(r.done)return landed(q,r.warn||'On the card, in '+b.to,r.warn?'warn':'ok');
say(q,size(off)+' of '+size(f.size)+', '+left(f.size-off)+' left')}}
all('.drop').forEach(function(d){var pick=d.querySelector('input');pick.onchange=function(){add(d,pick.files);pick.value=''};
d.ondragover=function(e){e.preventDefault();d.classList.add('over')};d.ondragleave=function(){d.classList.remove('over')};
d.ondrop=function(e){e.preventDefault();d.classList.remove('over');var got=[].slice.call(e.dataTransfer.files);add(d,pick.multiple?got:got.slice(0,1))}});
function form(id){var el=$(id);if(!el)return;el.onsubmit=async function(e){e.preventDefault();var out=el.querySelector('.said');
out.textContent='Checking';out.className='said note';var data=new URLSearchParams(new FormData(el)),r;
try{r=await call('POST',id,data)}catch(x){out.textContent='The handheld did not answer';out.className='said why';return}
out.textContent=r.said||'Refused';out.className='said '+(r.ok?'ok':'why');if(r.ok)how(el.closest('.step'),'Done',true);
var pw=el.querySelector('[type=password]');if(pw)pw.value=''}}
form('cheevos');form('scraper');form('aikey');
async function look(){if(stopped)return;try{var s=await call('GET','status');$('room').textContent=s.free==null?'':size(s.free)+' free on the card.'}catch(e){}setTimeout(look,5000)}look();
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
    fn every_step_has_its_own_place_and_skip_and_the_first_is_open() {
        let html = page(&Shown {
            sign_ins: true,
            scraper: true,
        });
        let steps: Vec<&str> = html.split("<details").skip(1).collect();
        assert_eq!(steps.len(), 6);
        for (i, step) in steps.iter().enumerate() {
            assert_eq!(step.matches(">Skip</button>").count(), 1, "step {}", i + 1);
            assert!(step.contains(&format!("\"num\">{}</b>", i + 1)));
            assert_eq!(step.starts_with(" class=\"step\" open"), i == 0);
        }
        for (step, place) in [
            (0, "type=\"file\" multiple"),
            (1, "data-as=\"gba_bios.bin\""),
            (1, "data-ps1"),
            (2, "data-as=\"prod.keys\""),
            (3, "id=\"cheevos\""),
            (4, "id=\"scraper\""),
            (5, "id=\"aikey\""),
        ] {
            assert!(steps[step].contains(place), "{place}");
        }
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
