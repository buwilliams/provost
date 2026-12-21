// Follow links in the returned markup. Some renderers prepare links for several
// possible states, so only the controls in the chosen state belong in search.
function pvRailCommands({product,products,scope,installPage,parentTitle,renderPage}){
  const pages=new Map(), commands=[]
  const template=document.createElement('template')
  const current=scope()[0]
  function visit(key,trail,name,icon,extra=''){
    const page=trail.at(-1),[area,record]=scope(key,trail)
    const global=installPage(page)
    if(global && key!==product)return
    // A Run has one destination. A form or source can belong to several records.
    const scoped=pvSourcesTitle(page)||['record-actions','edit','new-task','requests','new-request'].includes(page)
    const id=[key,scoped?area:'',page].join('/')
    const title=parentTitle(page,key)
    const existing=pages.get(id)
    if(existing){
      if(name!==existing.title)existing.keywords+=' '+name
      return
    }
    const parent=trail.length>1?parentTitle(trail.at(-2),key):''
    const owner=global?'Provost':products[key].name
    const run=page==='run'||page==='past-live'?extra.match(/\bRUN-\d+\b/)?.[0]:''
    const context=run||(global||area==='home'||record===name?parent:record)
    const detail=owner+(context&&context!==owner?' · '+context:'')
    const route={key,trail}
    const kind=area==='home'?'':area.startsWith('fea-')?'feature':area.split('-')[0]
    const item={title:name||title,detail,keywords:[title,extra,page==='edit'?'edit':''].join(' '),
      context:[parent,kind].join(' '),icon:icon||'next',
      route,local:key===product,preferred:key===product&&area===current}
    pages.set(id,item)
  }
  // Breadth first keeps Back useful even when several records link to each other.
  visit(product,['home','workspace'],'Provost menu','home','workspace installation')
  for(const key of [product,...Object.keys(products).filter(k=>k!==product)]){
    visit(key,['home'],products[key].name,'layers','product home')
    visit(key,['home','sessions'],'Open sessions','lamp','conversations')
  }
  for(const item of pages.values()){
    const {key,trail}=item.route
    const page=trail.at(-1), registry=new Map()
    template.innerHTML=renderPage(key,trail,registry)
    if(page==='home'){
      item.action='product'
      item.value=key
      item.detail='Product'
    }
    commands.push(item)
    for(const el of template.content.querySelectorAll('button')){
      const {action,value}=el.dataset
      const text=el.querySelector('span')?.firstChild?.textContent||el.textContent
      const extra=el.querySelector('small')?.textContent||''
      if(action==='go'){
        const title=value==='run'?products[key].run:/^(task|attempts|evidence)-/.test(value)?parentTitle(value,key):text
        visit(key,[...trail,value],title,el.dataset.icon,extra+' '+text)
        continue
      }
      // Sessions and file selection have direct shortcuts in the workspace.
      if(!['review','filter','restore-example'].includes(action))continue
      const command=registry.get(value)
      if(command&&!command.message){
        // Search for a form by its submit label too. Opening a form never saves it.
        item.keywords+=' '+command.title+' '+text
        continue
      }
      const name=scope(key,trail)[1]
      const owner=installPage(page)?'Provost':products[key].name
      const context=name!==owner&&!installPage(page)?name:item.title
      commands.push({title:text,detail:owner+' · '+context,icon:'jump',
        context:[item.title,item.context].join(' '),
        keywords:[command?.submit,action==='restore-example'?'resume saved session':'',
          value.startsWith('delete-')?'delete':''].join(' '),
        action,value,route:item.route,local:item.local,preferred:item.preferred})
    }
  }
  return commands
}

// Allow one inserted, missing, changed or transposed letter in a longer word.
function pvNearWord(a,b){
  if(Math.abs(a.length-b.length)>1)return false
  let i=0
  while(i<a.length&&a[i]===b[i])i++
  if(a.length!==b.length)return a.length>b.length
    ?a.slice(i+1)===b.slice(i):a.slice(i)===b.slice(i+1)
  return a.slice(i+1)===b.slice(i+1)||
    (a[i]===b[i+1]&&a[i+1]===b[i]&&a.slice(i+2)===b.slice(i+2))
}

function pvMatch(term,text,visible=true){
  if(!text)return 0
  if(text===term)return 100
  if(text.startsWith(term))return 90
  if(text.includes(' '+term))return 82
  if(term.length<2)return 0
  // Keep identifiers precise while accepting RUN42 for RUN-42.
  if(/\d/.test(term))return text.replace(/\brun (\d+)/g,'run$1 r$1').split(' ').includes(term)?74:0
  const words=text.split(' ')
  if(visible){
    const initials=words.map(word=>word[0]).join('')
    if(initials===term)return 102
    if(initials.startsWith(term)||words.filter(w=>w.length>1).map(w=>w[0]).join('')===term)return 92
    if(text.includes(term))return 74
  }
  if(term.length>=4&&words.some(word=>pvNearWord(term,word)))return 70
  // Hidden aliases can be long lists of unrelated words. Never stitch their
  // letters together to produce a match the reader cannot see.
  if(!visible)return 0

  // Match letters in order. Prefer compact runs and starts of words.
  let next=0,gaps=0,boundaries=0
  for(const letter of term){
    const pos=text.indexOf(letter,next)
    if(pos<0)return 0
    if(pos===0||text[pos-1]===' ')boundaries++
    if(next||text[pos-1]!==' ')gaps+=pos-next
    next=pos+letter.length
  }
  if(gaps>term.length*3)return 0
  return 50+Math.min(12,boundaries*4)-Math.min(45,gaps*2)
}

function pvCommandScore(entry,query,terms){
  const session=entry.action==='session'
  let total=0,direct=false
  for(const term of terms){
    const title=pvMatch(term,entry.name)
    const alias=pvMatch(term,entry.aliases,false)
    const detail=Math.max(pvMatch(term,entry.contextName,false),...entry.details.map(part=>pvMatch(term,part)))
    if(title||alias||(detail&&(session||!entry.route)))direct=true
    const best=Math.max(title?title+24:0,alias,detail)
    if(!best)return 0
    total+=best
  }
  // Let a product name narrow a search without listing every page in it.
  if(!direct)return 0
  const sessionQuery=session&&['open sessions','sessions','session','agents','ready','working'].includes(query)
  const phrase=sessionQuery?160:entry.name===query?100:entry.name.startsWith(query)?Math.min(40,query.length*4):0
  return total/terms.length+phrase+(entry.preferred?4:0)+(entry.local?2:0)+
    (session||entry.action==='new-session'?8:0)
}

function pvCommandMenu(root,build,run,icon,safe){
  const dialog=root.querySelector('#pv-commands')
  const input=dialog.querySelector('input')
  const list=dialog.querySelector('[role=listbox]')
  const status=dialog.querySelector('[role=status]')
  let entries=[],matches=[],active=-1
  const normalize=value=>value.toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f]/g,'')
    .replace(/[^\p{L}\p{N}]+/gu,' ').trim()

  function select(index,scroll=true){
    if(!matches.length)return
    list.querySelector('[aria-selected=true]')?.setAttribute('aria-selected','false')
    active=(index+matches.length)%matches.length
    const row=list.querySelector('#pv-match-'+active)
    row.setAttribute('aria-selected','true')
    input.setAttribute('aria-activedescendant',row.id)
    if(scroll)row.scrollIntoView({block:'nearest'})
  }
  function search(){
    const query=normalize(input.value)
    const terms=query.split(' ')
    if(query){
      matches=[]
      for(const entry of entries){
        const score=pvCommandScore(entry,query,terms)
        if(score)matches.push({entry,score})
      }
      matches.sort((a,b)=>b.score-a.score)
      matches=matches.map(result=>result.entry)
    }else{
      matches=entries.filter(item=>item.shortcut)
    }
    active=-1
    input.removeAttribute('aria-activedescendant')
    let group=''
    list.innerHTML=matches.map((item,i)=>{
      let header=''
      if(!query && item.shortcut!==group){
        group=item.shortcut
        header='<div class="pv-kicker" role="presentation">'+safe(group)+'</div>'
      }
      const mark=item.action==='session'?'<span class="pv-status '+(item.ready?'':'working')+'"></span>':icon(item.icon)
      return header+'<div role="option" aria-selected="false" id="pv-match-'+i+'" data-index="'+i+'">'+
        mark+'<span>'+safe(item.title)+'</span><small>'+safe(item.detail)+'</small></div>'
    }).join('')||'<p>No matches. Try a product, session or action.</p>'
    status.textContent=matches.length+(matches.length===1?' result':' results')
    list.scrollTop=0
    select(0,false)
  }
  function open(){
    if(dialog.open)return
    entries=build()
    for(const item of entries){
      item.name=normalize(item.title)
      item.aliases=normalize(item.keywords||'')
      item.details=item.detail.split(' · ').map(normalize)
      item.contextName=normalize(item.context||'')
    }
    input.placeholder=matchMedia('(max-width: 520px)').matches?'Search Provost…':'Search sessions, pages and actions…'
    input.value=''
    search()
    dialog.showModal()
    input.focus()
  }
  function choose(index){
    const item=matches[index]
    if(!item)return
    dialog.close()
    run(item)
  }
  document.addEventListener('keydown',event=>{
    if(!(event.ctrlKey||event.metaKey)||event.altKey||event.key.toLowerCase()!=='k')return
    event.preventDefault()
    if(!event.repeat)dialog.open?dialog.close():open()
  },true)
  dialog.addEventListener('keydown',event=>{
    event.stopPropagation()
    if(event.isComposing||event.target!==input)return
    if(event.key==='ArrowDown'||event.key==='ArrowUp'){
      event.preventDefault()
      select(active+(event.key==='ArrowDown'?1:-1))
    }else if(event.key==='Enter'){
      event.preventDefault()
      choose(active)
    }
  })
  input.addEventListener('input',search)
  list.addEventListener('pointermove',event=>{
    const row=event.target.closest('[role=option]')
    if(row&&active!==Number(row.dataset.index))select(Number(row.dataset.index),false)
  })
  list.addEventListener('click',event=>{
    const row=event.target.closest('[role=option]')
    if(row)choose(Number(row.dataset.index))
  })
  dialog.addEventListener('click',event=>{
    event.stopPropagation()
    if(event.target===dialog||event.target.closest('button'))dialog.close()
  })
  return {open,close:()=>dialog.close()}
}
