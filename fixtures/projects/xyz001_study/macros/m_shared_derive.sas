/*----------------------------------------------------------------------------
  Macro    : %derive_soc_order
  Purpose  : Attach the SOC display order used by every AE table.
  Params   : data=  dataset carrying SOC
             out=   dataset to create
  Example  : %derive_soc_order(data=work.coded, out=work.ordered);
  ----------------------------------------------------------------------------
  Includes m_shared_lookup.sas, which includes this file. See the note there.
  ----------------------------------------------------------------------------*/
%include "&root/macros/m_shared_lookup.sas";

%macro derive_soc_order(data=, out=);

   proc sql;
      create table &out as
      select a.*, coalesce(b.socord, 999) as SOCORD
      from &data as a
      left join ref.ae_soc_order as b
        on upcase(a.soc) = upcase(b.soc);
   quit;

%mend derive_soc_order;
