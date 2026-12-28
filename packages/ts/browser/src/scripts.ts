// The functions a run calls in a page, the same texts as the Rust crate's `scripts` module holds.
// Each is one constant that takes its arguments, so nothing of a plan is ever written into one.

/**
 * The function the marked texts of a page are found by, handed how many a run shoots.
 *
 * It reads every text node and the attributes somebody meets for the markers of
 * `lunarlight-textmark`, in the page, its open shadow roots and its frames of the same origin, and
 * counts the frames it cannot look into. It answers with JSON: each marker before a text as it
 * stands, where it is, its box in whole CSS pixels of the document, whether any of it is seen, and
 * whether its end is there.
 */
export const FIND: string =
    'function(most){' +
    String.raw`var found=[],frames=0,opener=/\u200C?\uDB40\uDC28(?:\uDB40[\uDC21-\uDC27\uDC2A-` +
    String.raw`\uDC7B\uDC7D\uDC7E])*\uDB40\uDC7C|\u200C?\uDB40\uDC29((?:\uDB40[\uDC21-\uDC7B` +
    String.raw`\uDC7D\uDC7E]){4})\uDB40\uDC7C/g;function shown(element){` +
    'return !element.checkVisibility||element.checkVisibility({' +
    'opacityProperty:true,visibilityProperty:true,contentVisibilityAuto:true});}' +
    'function clipped(element,box){' +
    'var style,edge,view,frame,at=element,fixed=false,moved=[0,0];while(at){' +
    'style=at.ownerDocument.defaultView.getComputedStyle(at);' +
    "if(!(fixed&&style.position==='static')&&/hidden|clip|auto|scroll/.test(style." +
    'overflowX+style.overflowY)&&at!==at.ownerDocument.documentElement&&at!==at.' +
    'ownerDocument.body){edge=at.getBoundingClientRect();' +
    'box=[Math.max(box[0],edge.left),Math.max(box[1],edge.top),Math.min(box[2],edge.' +
    "right),Math.min(box[3],edge.bottom)];}if(style.position==='fixed'){fixed=true;}" +
    'view=at.ownerDocument.defaultView;' +
    'at=at.assignedSlot||at.parentElement||(at.getRootNode().host||null);' +
    'frame=at||view===window?null:view.frameElement;if(frame){if(!shown(frame)){' +
    'return [0,0,0,0];}' +
    'box=[Math.max(box[0],0),Math.max(box[1],0),Math.min(box[2],view.innerWidth),Math' +
    '.min(box[3],view.innerHeight)];edge=inner(frame);' +
    'box=[box[0]+edge[0],box[1]+edge[1],box[2]+edge[0],box[3]+edge[1]];' +
    'moved=[moved[0]+edge[0],moved[1]+edge[1]];at=frame;fixed=false;}}' +
    'return [box[0]-moved[0],box[1]-moved[1],box[2]-moved[0],box[3]-moved[1]];}' +
    'function inner(frame){var edge=frame.getBoundingClientRect();' +
    'return [edge.left+frame.clientLeft,edge.top+frame.clientTop];}' +
    'function put(raw,where,element,boxes,whole,shift){var box=null,at,one,cut;' +
    'for(at=0;at<boxes.length;at++){one=boxes[at];if(one.width>0&&one.height>0){' +
    'box=box?[Math.min(box[0],one.left),Math.min(box[1],one.top),Math.max(box[2],one.' +
    'right),Math.max(box[3],one.bottom)]:[one.left,one.top,one.right,one.bottom];}}' +
    'var visible=false;if(box){cut=clipped(element,box);' +
    'visible=shown(element)&&cut[2]>cut[0]&&cut[3]>cut[1];if(visible){box=cut;}}else{' +
    'box=[0,0,0,0];}' +
    'var left=Math.floor(box[0]+shift[0]),top=Math.floor(box[1]+shift[1]);' +
    'return [raw,where,left,top,Math.ceil(box[2]+shift[0])-left,Math.ceil(box[3]+' +
    'shift[1])-top,visible,whole];}function texts(root,shift){' +
    'var doc=root.ownerDocument||root,walk=doc.createTreeWalker(root,5),node=walk.' +
    'currentNode,open=[],last=null,match,mark,at,range,inside;' +
    'function close(mark,node,to,whole){range=doc.createRange();' +
    'range.setStart(mark.node,mark.from);range.setEnd(node,to);' +
    "found[mark.at]=put(mark.raw,'text',mark.node.parentElement||root.host||doc." +
    'documentElement,range.getClientRects(),whole,shift);}while(node){' +
    'if(node.nodeType===3&&!/^(script|style|title|template|noscript|textarea)$/.test(' +
    "(node.parentElement||{}).localName||'')){opener.lastIndex=0;last=node;" +
    'while((match=opener.exec(node.data))){if(match[1]===undefined){' +
    'if(found.length<=most){open.push({' +
    'raw:match[0],check:match[0].slice(-10,-2),node:node,from:opener.lastIndex,at:' +
    'found.length});found.push(null);}}else{for(at=open.length-1;at>=0;at--){' +
    'if(open[at].check===match[1]){mark=open.splice(at,1)[0];' +
    'close(mark,node,match.index,true);break;}}}}}else if(node.nodeType===1){' +
    "['placeholder','title','aria-label','alt','value'].forEach(function(name){" +
    "var said=name==='value'?(/^(button|submit|reset)$/.test(node.type)&&node." +
    "localName==='input'?node.value:null):node.getAttribute(name);if(said){" +
    'opener.lastIndex=0;while((match=opener.exec(said))){' +
    'if(match[1]===undefined&&found.length<=most){' +
    String.raw`var from=opener.lastIndex,ends=said.indexOf('\uDB40\uDC29'+match[0].slice(-10,-2` +
    String.raw`)+'\uDB40\uDC7C',from)>=0;` +
    'found.push(put(match[0],name,node,[node.getBoundingClientRect()],ends,shift));' +
    'opener.lastIndex=from;}}}});if(node.shadowRoot){texts(node.shadowRoot,shift);}' +
    'if(/^i?frame$/.test(node.localName)){inside=null;try{' +
    'inside=node.contentDocument;}catch(e){}if(inside&&inside.documentElement){' +
    'at=inner(node);texts(inside,[shift[0]+at[0],shift[1]+at[1]]);}else{frames++;}}}' +
    'node=walk.nextNode();}open.forEach(function(mark){' +
    'close(mark,mark.node,mark.node.data.length,false);});}' +
    'texts(document,[window.scrollX,window.scrollY]);return JSON.stringify({' +
    'texts:found,frames:frames});}';

/**
 * The function that draws a box around a rectangle of the document, handed its corner and its size,
 * in place of the one it drew before. The box is in the browser's top layer where it has one, so
 * that a dialog does not cover it, and takes no room.
 */
export const HIGHLIGHT: string =
    'function(x,y,width,height){' +
    "var id='lunarlight-highlight',box=document.getElementById(id);if(box){" +
    "box.remove();}box=document.createElement('div');box.id=id;" +
    "box.setAttribute('popover','manual');box.style.cssText='all:initial;" +
    'position:absolute;display:block;box-sizing:border-box;pointer-events:none;' +
    'margin:0;padding:0;background:transparent;border:2px solid #e6007a;' +
    "border-radius:3px;z-index:2147483647;left:'+(x-4)+'px;top:'+(y-4)+'px;" +
    "width:'+(width+8)+'px;height:'+(height+8)+'px';" +
    'document.documentElement.appendChild(box);if(box.showPopover){box.showPopover();' +
    "}return 'done';}";

/**
 * The function a step is carried out by, handed what to do, the selector of the element and the
 * value. It answers `done`; `absent`, where there is nothing to do it to yet; or `unfit`, where
 * there never will be.
 */
export const ACT: string =
    'function(action,selector,value,origin){' +
    "if(action==='fill'&&location.origin!==origin){return 'elsewhere';}" +
    "if(action==='address'){" +
    "return location.origin+location.pathname===value?'done':'absent';}" +
    'function find(root){var hit=root.querySelector(selector),all,at;if(hit){' +
    "return hit;}all=root.querySelectorAll('*');for(at=0;at<all.length;at++){" +
    'if(all[at].shadowRoot&&(hit=find(all[at].shadowRoot))){return hit;}}return null;' +
    "}var element;try{element=find(document);}catch(e){return 'unfit';}" +
    'if(!element||(element.checkVisibility&&!element.checkVisibility({' +
    "visibilityProperty:true}))){return 'absent';}if(action==='wait'){return 'done';}" +
    "if(element.disabled){return 'absent';}if(action==='click'){" +
    "setTimeout(function(){element.click();},0);return 'done';}" +
    "var kind=element.localName==='textarea'?HTMLTextAreaElement:element.localName===" +
    "'input'?HTMLInputElement:null;" +
    'if(!kind||element.readOnly||/^(checkbox|radio|file|button|submit|reset|image|' +
    "hidden)$/.test(element.type)){return 'unfit';}element.focus();" +
    "Object.getOwnPropertyDescriptor(kind.prototype,'value').set.call(element,value);" +
    "element.dispatchEvent(new Event('input',{bubbles:true,composed:true}));" +
    "element.dispatchEvent(new Event('change',{bubbles:true}));return 'done';}";

/**
 * The function that answers with every element that may have a shadow root and shows none, which
 * only the browser can tell a closed one of.
 */
export const HOSTS: string =
    'function(){' +
    "return Array.from(document.querySelectorAll('*')).filter(function(element){" +
    "return !element.shadowRoot&&(element.localName.indexOf('-')>0||/^(article|aside|" +
    'blockquote|body|div|footer|h[1-6]|header|main|nav|p|section|span)$/.test(element' +
    '.localName));}).slice(0,10000);}';
