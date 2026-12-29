import { mount } from 'svelte'
import './theme.css'
import './phone.css'
import { connect } from './link.svelte'
import Phone from './Phone.svelte'

connect()
mount(Phone, { target: document.getElementById('app')! })
