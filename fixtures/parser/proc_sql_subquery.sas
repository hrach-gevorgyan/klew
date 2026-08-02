/* Subqueries in the where clause and in the from clause. The nested tables
   are reads too — missing them is the classic PROC SQL lineage hole. */

proc sql;

   create table work.high_ae as
      select *
        from adam.adae
       where usubjid in (select usubjid
                           from adam.adsl
                          where saffl = "Y"
                            and age >= 65)
         and aedecod in (select aedecod
                           from work.ae_of_interest);

   create table work.per_site as
      select siteid,
             mean(n_ae) as mean_ae
        from (select d.siteid,
                     count(a.aedecod) as n_ae
                from sdtm.dm as d
                left join adam.adae as a
                  on d.usubjid = a.usubjid
               group by d.siteid, d.usubjid)
       group by siteid;

quit;
