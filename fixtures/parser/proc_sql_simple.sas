/* The basic PROC SQL shapes: create-as-select, a table alias, a computed
   column, and a create with no select (from a literal column list). */

proc sql noprint;

   create table work.ae_counts as
      select a.usubjid,
             count(*) as n_ae,
             max(a.aesevn) as max_sev
        from adam.adae as a
       where a.trtemfl = "Y"
       group by a.usubjid;

   create table work.subject_list as
      select distinct usubjid
        from adam.adsl
       where saffl = "Y"
       order by usubjid;

   select count(distinct usubjid) into :n_subj trimmed
     from adam.adsl;

quit;
