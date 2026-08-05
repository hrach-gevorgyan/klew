/*----------------------------------------------------------------------------
  Macro    : %shared_lookup
  Purpose  : Resolve a coded term against the reference dictionaries.
  Params   : data=  dataset carrying the coded term
             term=  the variable holding the term
             dict=  MEDDRA or WHODRUG
             out=   dataset to create
  Example  : %shared_lookup(data=work.ae, term=AETERM, dict=MEDDRA, out=work.coded);
  ----------------------------------------------------------------------------
  Includes m_shared_derive.sas for %derive_soc_order, which in turn includes
  this file for %shared_lookup. Neither will compile alone and whichever is
  submitted first sees the other half-defined.
  ----------------------------------------------------------------------------*/
%include "&root/macros/m_shared_derive.sas";

%macro shared_lookup(data=, term=, dict=, out=);

   proc sql;
      create table &out as
      select a.*, b.soc, b.pt, b.dictver
      from &data as a
      left join ref.&dict as b
        on upcase(a.&term) = upcase(b.verbatim);
   quit;

   %derive_soc_order(data=&out, out=&out);

%mend shared_lookup;
